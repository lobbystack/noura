//! The AI page, Noura's tool prompt and the AI providers section of
//! Settings through AccessKit: an answer streaming in shows as Markdown,
//! Stop ends it, a message goes out without a prompt, the tool prompt
//! names the action and the call's fields and starts on Deny, the
//! provider form labels each field and hides the key, and each model's
//! switch turns it on and off.

use crate::{own_object, support};
use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use app_core::{
    Platform, ViewKind, ViewNode,
    ai_client::{
        AiKeyCheck, AiProviderConfig, AiProviderEventStream, AiProviderStreamEvent, AiStreamer,
        AiToolCall, ResolvedAiStreamRequest, Result,
    },
};
use egui::{Event, Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use futures::StreamExt;
use support::{
    FakePicker, FakeSystem, create_workspace, harness_with,
    kit::{Ui, focused, open_page},
    plugins::{self, CHAT, ORBS, TRANSCRIPTION},
    press, press_with, set_up_provider, settle, wait_until,
};

/// The chat message box.
const MESSAGE: &str = "Ask anything";

/// A provider that streams one piece of text, then waits until Noura
/// cancels the request.
#[derive(Default)]
struct Waiting {
    requests: AtomicUsize,
    dropped: Arc<AtomicBool>,
    /// What it says about a key: that it works, unless a test says
    /// otherwise.
    key: std::sync::Mutex<Option<AiKeyCheck>>,
    /// What it lists for LM Studio `/v1/models`.
    models: std::sync::Mutex<Option<Result<Vec<String>>>>,
}

struct Dropped(Arc<AtomicBool>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl AiStreamer for Waiting {
    fn check_key<'a>(
        &'a self,
        _provider: &'a AiProviderConfig,
        _key: &'a str,
    ) -> Pin<Box<dyn Future<Output = AiKeyCheck> + Send + 'a>> {
        let said = self.key.lock().unwrap().unwrap_or(AiKeyCheck::Accepted);
        Box::pin(async move { said })
    }

    fn list_models<'a>(
        &'a self,
        _provider: &'a AiProviderConfig,
        _key: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<String>>> + Send + 'a>> {
        let result = match self.models.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(Vec::new()),
        };
        Box::pin(async move { result })
    }

    fn stream(
        &self,
        _request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        let dropped = Dropped(self.dropped.clone());
        Box::pin(async move {
            let text = futures::stream::iter([Ok(AiProviderStreamEvent::TextDelta(
                "Seeds **sprout** in spring".to_owned(),
            ))]);
            // Holds the guard until Noura drops the stream.
            let waiting = futures::stream::unfold(dropped, |dropped| async move {
                futures::future::pending::<()>().await;
                drop(dropped);
                None
            });
            let stream: AiProviderEventStream = Box::pin(text.chain(waiting));
            Ok(stream)
        })
    }
}

struct Opened {
    harness: Ui,
    provider: Arc<Waiting>,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace with the AI plugin on and the provider Local set up,
/// opened at launch on the AI page.
fn opened() -> Option<Opened> {
    opened_choosing(None)
}

/// The same, with `choice` as the provider and model kept for plain chats.
fn opened_choosing(choice: Option<&str>) -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    plugins::install_shipped(app_data.path(), parent.path(), &[CHAT], true)?;
    set_up_provider(app_data.path());
    if let Some(choice) = choice {
        std::fs::write(app_data.path().join("ai/default-orb.json"), choice).unwrap();
    }
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    let provider = Arc::new(Waiting::default());
    harness
        .state_mut()
        .app_mut()
        .set_ai_client(provider.clone());
    settle(&mut harness);
    support::kit::open_page(&mut harness, "Chat");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, MESSAGE)
            .is_some()
    });
    Some(Opened {
        harness,
        provider,
        _folders: (app_data, parent),
    })
}

/// Write `text` in the message box and press Send.
fn send(harness: &mut Ui, text: &str) {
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

/// The text of every label in the window.
fn all_labels(harness: &Ui) -> Vec<String> {
    texts(harness.query_all(By::new().role(Role::Label)))
}

/// The text the labels among `nodes` show.
fn texts<'a>(nodes: impl Iterator<Item = egui_kittest::Node<'a>>) -> Vec<String> {
    nodes
        .filter_map(|node| node.accesskit_node().value())
        .collect()
}

#[test]
fn the_answer_streams_in_as_markdown_and_stop_ends_it() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;

    send(harness, "When do seeds sprout?");
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"sprout".to_owned())
    });
    let shown = all_labels(harness);
    assert!(shown.contains(&"Seeds ".to_owned()), "{shown:?}");
    assert!(shown.contains(&" in spring".to_owned()), "{shown:?}");
    assert!(
        !shown.iter().any(|label| label.contains("**")),
        "the Markdown draws: {shown:?}"
    );
    // Your message and the answer, each named for screen readers by who
    // wrote it.
    let yours = harness.get_by_role_and_label(Role::Article, "You");
    assert_eq!(
        texts(yours.query_all(By::new().role(Role::Label))),
        ["When do seeds sprout?"]
    );
    harness.get_by_role_and_label(Role::Article, "Noura");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    // Stop takes Send's place in the message box while the answer streams.
    let form = harness.get_by_role_and_label(Role::Form, MESSAGE);
    assert!(form.query_by_role_and_label(Role::Button, "Send").is_none());
    let copies = |harness: &Ui| {
        harness
            .query_all_by_role_and_label(Role::Button, "Copy")
            .count()
    };
    assert_eq!(copies(harness), 0, "the answer still comes in");

    form.get_by_role_and_label(Role::Button, "Stop").click();
    settle(harness);
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Stopped.".to_owned())
    });
    assert!(opened.provider.dropped.load(Ordering::SeqCst));
    let harness = &mut opened.harness;
    let form = harness.get_by_role_and_label(Role::Form, MESSAGE);
    assert!(form.query_by_role_and_label(Role::Button, "Stop").is_none());
    form.get_by_role_and_label(Role::Button, "Send");
    // The partial answer stays, and Copy under it copies it as written.
    assert!(all_labels(harness).contains(&"sprout".to_owned()));
    assert_eq!(copies(harness), 1);
    let copy = harness.get_by_role_and_label(Role::Button, "Copy");
    let details = copy.accesskit_node().description().unwrap_or_default();
    assert!(details.starts_with("llama3 \u{b7} "), "{details}");
    copy.click();
    harness.step();
    assert!(
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .any(|command| matches!(
                command,
                egui::OutputCommand::CopyText(text) if text == "Seeds **sprout** in spring"
            ))
    );
}

#[test]
fn an_empty_thread_shows_one_line_and_the_message_box_with_no_icon_or_provider() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    assert!(harness.query_by_label("How can I help?").is_some());
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    // The empty state is its line and nothing else: no icon.
    let view = harness
        .state()
        .app()
        .plugin_frame()
        .page("plugin:chat:chat")
        .cloned()
        .expect("the page shows")
        .expect("the page draws");
    let empty = find_kind(view.root(), &|kind| matches!(kind, ViewKind::Empty { .. }))
        .expect("the empty thread shows its line");
    assert!(
        matches!(
            empty,
            ViewKind::Empty {
                icon: None,
                detail: None,
                ..
            }
        ),
        "{empty:?}"
    );
    // The model lives in the message box.
    let form = harness.get_by_role_and_label(Role::Form, MESSAGE);
    form.get_by_role_and_label(Role::ComboBox, "Model");
    // Send waits until the box holds more than spaces.
    assert!(
        form.get_by_role_and_label(Role::Button, "Send")
            .accesskit_node()
            .is_disabled()
    );
    // The box has the keyboard once you click it, and Enter sends.
    harness
        .get_by_role_and_label(Role::Form, MESSAGE)
        .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Form, MESSAGE)
        .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
        .type_text("Hello");
    settle(harness);
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"sprout".to_owned())
    });
    assert_eq!(opened.provider.requests.load(Ordering::SeqCst), 1);
    let harness = &mut opened.harness;
    assert!(harness.query_by_label("How can I help?").is_none());
    // The box empties once it sends.
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Form, MESSAGE)
            .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
            .value()
            .as_deref(),
        Some("")
    );
}

/// The first view node under `node` whose kind `wanted` matches.
fn find_kind(node: &ViewNode, wanted: &dyn Fn(&ViewKind) -> bool) -> Option<ViewKind> {
    if wanted(&node.kind) {
        return Some(node.kind.clone());
    }
    node.children
        .iter()
        .find_map(|child| find_kind(child, wanted))
}

/// What the message box holds.
fn written(harness: &Ui) -> String {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
        .value()
        .unwrap_or_default()
}

fn new_chat(harness: &mut Ui) {
    harness
        .get_by_role_and_label(Role::Button, "New chat")
        .click();
    settle(harness);
}

fn write(harness: &mut Ui, text: &str) {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
        .type_text(text);
    settle(harness);
}

#[test]
fn an_unsent_message_stays_in_its_chat_and_a_new_chat_keeps_its_own_once_it_starts() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let pick = |harness: &mut Ui, chat: &str| {
        harness
            .get_by_role_and_label(Role::ListBox, "Chats")
            .get_by_role_and_label(Role::ListBoxOption, chat)
            .click();
        settle(harness);
    };
    send(harness, "When do seeds sprout?");
    // The keyboard stays in the box once the chat has its ID, and so does
    // what you write there while the answer comes.
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"sprout".to_owned())
    });
    assert!(
        harness
            .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
            .is_focused()
    );
    harness.event(egui::Event::Text("And beans?".into()));
    settle(harness);
    assert_eq!(written(harness), "And beans?");
    harness
        .get_by_role_and_label(Role::Form, MESSAGE)
        .get_by_role_and_label(Role::Button, "Stop")
        .click();
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Stopped.".to_owned())
            && harness
                .query_by_role_and_label(Role::ListBox, "Chats")
                .is_some()
            && !labels_of(harness, (Role::ListBox, "Chats")).is_empty()
    });
    assert_eq!(written(harness), "And beans?");
    let first = labels_of(harness, (Role::ListBox, "Chats"))[0].clone();

    new_chat(harness);
    assert_eq!(written(harness), "", "a new chat starts empty");
    assert!(
        harness
            .get_by_role_and_label(Role::MultilineTextInput, MESSAGE)
            .is_focused(),
        "you can write at once"
    );
    write(harness, "Which pots?");
    pick(harness, &first);
    assert_eq!(written(harness), "And beans?");
    new_chat(harness);
    assert_eq!(written(harness), "Which pots?");
}

/// A workspace with one chat, whose answer you stopped, and the chat's title.
fn chatted() -> Option<(Opened, String)> {
    let mut opened = opened()?;
    let harness = &mut opened.harness;
    send(harness, "When do seeds sprout?");
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"sprout".to_owned())
    });
    harness
        .get_by_role_and_label(Role::Form, MESSAGE)
        .get_by_role_and_label(Role::Button, "Stop")
        .click();
    settle(harness);
    let chats = || (Role::ListBox, "Chats");
    // Once the stopped answer is written, the chat stays as the menu saw it.
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Stopped.".to_owned())
            && harness
                .query_by_role_and_label(chats().0, chats().1)
                .is_some()
            && !labels_of(harness, chats()).is_empty()
    });
    let mut title = labels_of(harness, chats());
    assert_eq!(title.len(), 1, "{title:?}");
    let title = title.remove(0);
    Some((opened, title))
}

/// With one window, a chat's name you still type is saved however you leave.
#[test]
fn a_chats_name_you_still_type_is_saved_however_you_leave() {
    for goes in own_object::ways_out() {
        let Some((mut opened, title)) = chatted() else {
            return;
        };
        let folder = opened._folders.1.path().join("Garden");
        let harness = &mut opened.harness;
        harness
            .get_by_role_and_label(Role::ListBox, "Chats")
            .get_by_role_and_label(Role::ListBoxOption, &title)
            .click_secondary();
        settle(harness);
        harness
            .get_by_label("Chat options")
            .get_by_role_and_label(Role::MenuItem, "Rename")
            .click();
        settle(harness);
        press_with(harness, Modifiers::COMMAND, Key::A);
        harness.event(Event::Text("Sowing dates".to_owned()));
        settle(harness);
        own_object::go_with_a_name(harness, goes, "chat", || {
            own_object::contents(&folder).iter().any(|(path, text)| {
                path.to_string_lossy().contains("Sowing dates")
                    || String::from_utf8_lossy(text).contains("Sowing dates")
            })
        });
    }
}

#[test]
fn a_chat_renames_and_expires_from_its_menu_in_the_sidebar() {
    let Some((mut opened, title)) = chatted() else {
        return;
    };
    let harness = &mut opened.harness;
    let chats = || (Role::ListBox, "Chats");
    let title = [title];

    // Sidebar rows omit the trailing More actions button; right-click opens the menu.
    harness
        .get_by_role_and_label(chats().0, chats().1)
        .get_by_role_and_label(Role::ListBoxOption, &title[0])
        .hover();
    settle(harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "More actions")
            .is_none(),
        "sidebar chat row should not show a More actions button"
    );
    harness
        .get_by_role_and_label(chats().0, chats().1)
        .get_by_role_and_label(Role::ListBoxOption, &title[0])
        .click_secondary();
    settle(harness);
    harness
        .get_by_label("Chat options")
        .get_by_role_and_label(Role::MenuItem, "Rename")
        .click();
    settle(harness);
    let field = harness.get_by_role_and_label(Role::TextInput, "Chat name");
    assert!(field.is_focused());
    harness
        .get_by_role_and_label(Role::TextInput, "Chat name")
        .type_text(" in spring");
    settle(harness);
    press(harness, Key::Enter);
    let renamed = format!("{} in spring", title[0]);
    wait_until(harness, |harness| {
        labels_of(harness, chats()) == [renamed.clone()]
    });

    // A name you still type is saved as you open another page.
    harness
        .get_by_role_and_label(chats().0, chats().1)
        .get_by_role_and_label(Role::ListBoxOption, &renamed)
        .click_secondary();
    settle(harness);
    harness
        .get_by_label("Chat options")
        .get_by_role_and_label(Role::MenuItem, "Rename")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::TextInput, "Chat name")
        .type_text(" again");
    settle(harness);
    harness.get_by_role_and_label(Role::Link, "Files").click();
    settle(harness);
    harness.get_by_role_and_label(Role::Link, "Chat").click();
    let renamed = format!("{renamed} again");
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(chats().0, chats().1)
            .is_some()
            && labels_of(harness, chats()) == [renamed.clone()]
    });

    // Remove after 30 days, from a right-click.
    harness
        .get_by_role_and_label(chats().0, chats().1)
        .get_by_role_and_label(Role::ListBoxOption, &renamed)
        .click_secondary();
    settle(harness);
    let menu_width = harness
        .get_by_label("Chat options")
        .get_by_role_and_label(Role::MenuItem, "Remove after 30 days")
        .rect()
        .width();
    assert!(
        menu_width <= 270.0,
        "expected compact Chat options menu, got {menu_width} px"
    );
    harness
        .get_by_label("Chat options")
        .get_by_role_and_label(Role::MenuItem, "Remove after 30 days")
        .click();
    settle(harness);
    // The menu then offers only to keep it.
    harness
        .get_by_role_and_label(chats().0, chats().1)
        .get_by_role_and_label(Role::ListBoxOption, &renamed)
        .click_secondary();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .get_by_label("Chat options")
            .get_by_role_and_label(Role::MenuItem, "Remove after 30 days")
            .accesskit_node()
            .is_disabled()
    });
    press(harness, Key::Escape);

    // New chat opens an empty thread, and selecting the renamed chat brings it back.
    harness
        .get_by_role_and_label(Role::Button, "New chat")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness.query_by_label("How can I help?").is_some()
    });
    harness
        .get_by_role_and_label(chats().0, chats().1)
        .get_by_role_and_label(Role::ListBoxOption, &renamed)
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Stopped.".to_owned())
    });
}

/// The labels of the options of the list `list`.
fn labels_of(harness: &Ui, list: (Role, &str)) -> Vec<String> {
    harness
        .get_by_role_and_label(list.0, list.1)
        .query_all(By::new().role(Role::ListBoxOption))
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

#[test]
fn a_message_goes_to_the_provider_without_a_prompt() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;

    send(harness, "When do seeds sprout?");
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"sprout".to_owned())
    });

    assert!(harness.query_by_role(Role::AlertDialog).is_none());
    assert_eq!(opened.provider.requests.load(Ordering::SeqCst), 1);
}

/// Scroll the node `role` labeled `label` in the group `group` into view,
/// then click it, as a click there does.
fn click_in(harness: &mut Ui, group: (Role, &str), role: Role, label: &str) {
    harness
        .get_by_role_and_label(group.0, group.1)
        .get_by_role_and_label(role, label)
        .scroll_to_me();
    settle(harness);
    harness
        .get_by_role_and_label(group.0, group.1)
        .get_by_role_and_label(role, label)
        .click();
    settle(harness);
}

/// Scroll the field into view, focus it and type `text`.
fn type_in(harness: &mut Ui, group: (Role, &str), role: Role, label: &str, text: &str) {
    click_in(harness, group, role, label);
    harness
        .get_by_role_and_label(group.0, group.1)
        .get_by_role_and_label(role, label)
        .type_text(text);
    settle(harness);
}

#[test]
fn a_listed_provider_connects_with_a_pasted_key() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .open_settings_at("ai-providers");
    settle(harness);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Each provider Noura connects to shows, with no badge until it's
    // connected.
    let openai = harness.get_by_role_and_label(Role::Group, "OpenAI");
    let shown = texts(openai.query_all(By::new().role(Role::Label)));
    assert!(
        !shown.iter().any(|text| text.contains("onnected")),
        "{shown:?}"
    );
    harness.get_by_role_and_label(Role::Group, "Anthropic");
    harness.get_by_role_and_label(Role::Group, "Local or custom");

    // Opening it shows one key field and Save key.
    let openai = (Role::Group, "OpenAI");
    click_in(harness, openai, Role::Button, "OpenAI");
    harness
        .get_by_role_and_label(openai.0, openai.1)
        .get_by_role_and_label(Role::PasswordInput, "API key");
    type_in(
        harness,
        openai,
        Role::PasswordInput,
        "API key",
        "sk-ui-test-key",
    );
    click_in(harness, openai, Role::Button, "Save key");
    checked(harness);

    let openai = harness.get_by_role_and_label(Role::Group, "OpenAI");
    assert!(texts(openai.query_all(By::new().role(Role::Label))).contains(&"Connected".to_owned()));
    let row = harness
        .state()
        .app()
        .ai_providers()
        .into_iter()
        .find(|row| row.kind == "openai")
        .expect("OpenAI is set up");
    assert!(row.has_key && row.enabled);
    assert_eq!(row.model, "gpt-6-luna");
    assert!(
        !all_labels(harness)
            .iter()
            .any(|label| label.contains("sk-ui-test-key"))
    );

    // A connected provider offers Remove key.
    click_in(harness, (Role::Group, "OpenAI"), Role::Button, "OpenAI");
    click_in(harness, (Role::Group, "OpenAI"), Role::Button, "Remove key");
    let openai = harness.get_by_role_and_label(Role::Group, "OpenAI");
    let shown = texts(openai.query_all(By::new().role(Role::Label)));
    assert!(!shown.contains(&"Connected".to_owned()), "{shown:?}");
}

/// As [`opened`], with Settings open on AI.
fn ai_settings() -> Option<Opened> {
    let mut opened = opened()?;
    opened
        .harness
        .state_mut()
        .app_mut()
        .open_settings_at("ai-providers");
    settle(&mut opened.harness);
    Some(opened)
}

const SEARCH: &str = "Search providers";

/// Type `text` in Search providers.
fn search(harness: &mut Ui, text: &str) {
    harness
        .get_by_role_and_label(Role::TextInput, SEARCH)
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::TextInput, SEARCH)
        .type_text(text);
    settle(harness);
}

/// Whether the provider list shows the provider `name`.
fn lists(harness: &Ui, name: &str) -> bool {
    harness.query_by_role_and_label(Role::Group, name).is_some()
}

/// Open the provider `name`, paste `key` and save it.
fn connect(harness: &mut Ui, name: &str, key: &str) {
    let group = (Role::Group, name);
    click_in(harness, group, Role::Button, name);
    type_in(harness, group, Role::PasswordInput, "API key", key);
    click_in(harness, group, Role::Button, "Save key");
    checked(harness);
}

/// Wait until the provider was asked about the key you saved.
fn checked(harness: &mut Ui) {
    wait_until(harness, |harness| {
        let tried = harness.state().app().ai_key_try();
        tried.is_none_or(|tried| tried.state != app_core::AiKeyTryState::Checking)
    });
    settle(harness);
}

/// A key the provider refuses says so where you pasted it, and stays there
/// to correct. One it couldn't be asked about is saved and says that.
#[test]
fn a_wrong_key_says_so_and_stays_in_its_field() {
    let Some(mut opened) = ai_settings() else {
        return;
    };
    let says = |provider: &Waiting, said| *provider.key.lock().unwrap() = Some(said);
    let provider = opened.provider.clone();
    let harness = &mut opened.harness;
    let openai = |harness: &Ui| {
        let row = harness.get_by_role_and_label(Role::Group, "OpenAI");
        texts(row.query_all(By::new().role(Role::Label))).join(" / ")
    };
    says(&provider, AiKeyCheck::Refused);
    connect(harness, "OpenAI", "sk-wrong");
    harness.get_by_role_and_label(Role::Alert, "OpenAI refused this key.");
    assert!(
        openai(harness).contains("Key refused"),
        "{}",
        openai(harness)
    );
    assert!(!openai(harness).contains("Connected"));
    let field = harness.get_by_role_and_label(Role::PasswordInput, "API key");
    assert_eq!(field.value().map(|key| key.chars().count()), Some(8));
    assert!(!choice(harness, "openai").connected);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    says(&provider, AiKeyCheck::Unknown);
    let row = (Role::Group, "OpenAI");
    click_in(harness, row, Role::Button, "Save key");
    checked(harness);
    assert!(
        openai(harness).contains("Not checked"),
        "{}",
        openai(harness)
    );
    assert!(harness.query_by_role(Role::Alert).is_none());
    assert!(choice(harness, "openai").connected);

    says(&provider, AiKeyCheck::Accepted);
    click_in(harness, row, Role::Button, "Check again");
    wait_until(harness, |harness| openai(harness).contains("Connected"));
}

/// The app's choice with catalog ID `id`.
fn choice(harness: &Ui, id: &str) -> app_core::AiProviderChoice {
    harness
        .state()
        .app()
        .ai_provider_choices()
        .into_iter()
        .find(|choice| choice.id == id)
        .expect("the catalog lists it")
}

/// Settings offers every provider in the bundled catalog, and a search
/// lists each one whose name or ID holds what you typed.
#[test]
fn search_finds_every_matching_provider_of_the_catalog() {
    let Some(mut opened) = ai_settings() else {
        return;
    };
    let harness = &mut opened.harness;
    let choices = harness.state().app().ai_provider_choices();
    assert_eq!(choices.len(), app_core::ai_provider_catalog().len());
    assert!(choices.len() >= 300, "{}", choices.len());

    search(harness, "a");
    let matching = choices
        .iter()
        .filter(|choice| choice.name.to_lowercase().contains('a') || choice.id.contains('a'))
        .count();
    assert!(matching > 200, "{matching}");
    // Each provider's row is a group named for it; two providers may
    // share a name, so count rows by each distinct name.
    let names: std::collections::BTreeSet<&str> =
        choices.iter().map(|choice| choice.name).collect();
    let rows: usize = names
        .iter()
        .map(|name| {
            harness
                .query_all_by_role_and_label(Role::Group, name)
                .count()
        })
        .sum();
    assert_eq!(rows, matching);
}

#[test]
fn an_empty_search_lists_the_featured_providers_only() {
    let Some(mut opened) = ai_settings() else {
        return;
    };
    let harness = &mut opened.harness;
    assert!(lists(harness, "Anthropic"));
    assert!(!lists(harness, "Neuralwatt"));
    assert!(lists(harness, "Local or custom"));
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    search(harness, "no such provider");
    assert!(harness.query_by_label("No providers").is_some());
    assert!(!lists(harness, "Anthropic"));
    assert!(lists(harness, "Local or custom"));
}

/// A search that finds Local or custom, by its name or by a provider set up
/// there, doesn't say that it found nothing.
#[test]
fn a_search_that_finds_local_or_custom_never_says_no_providers() {
    for (name, query) in [("Local", " LOCAL or"), ("Kitchen shelf", "kitchen sh")] {
        let Some(mut opened) = ai_settings() else {
            return;
        };
        let harness = &mut opened.harness;
        let app = harness.state_mut().app_mut();
        app.save_ai_provider(app_core::AiProviderInput {
            id: None,
            name: name.into(),
            kind: "ollama".into(),
            model: "llama3".into(),
            endpoint: None,
            enabled: true,
            key: None,
            context_window: None,
            shown_models: None,
            hidden_models: None,
        })
        .unwrap();
        search(harness, query);
        assert!(!lists(harness, "Anthropic"), "{query}");
        assert!(lists(harness, "Local or custom"), "{query}");
        assert!(harness.query_by_label("No providers").is_none(), "{query}");
    }
}

#[test]
fn a_searched_provider_connects_and_stays_listed_once_the_search_clears() {
    let Some(mut opened) = ai_settings() else {
        return;
    };
    let harness = &mut opened.harness;
    search(harness, "  NEURAL ");
    assert!(lists(harness, "Neuralwatt"));
    assert!(!lists(harness, "Anthropic"));
    connect(harness, "Neuralwatt", "sk-neural");

    let neuralwatt = choice(harness, "neuralwatt");
    assert!(neuralwatt.connected);
    let row = harness
        .state()
        .app()
        .ai_providers()
        .into_iter()
        .find(|row| Some(&row.id) == neuralwatt.provider.as_ref())
        .expect("Neuralwatt is set up");
    assert_eq!(
        row.endpoint.as_deref(),
        Some("https://api.neuralwatt.com/v1/")
    );

    harness
        .get_by_role_and_label(Role::TextInput, SEARCH)
        .focus();
    settle(harness);
    for _ in 0.."  NEURAL ".len() {
        press(harness, Key::Backspace);
    }
    assert_eq!(
        harness
            .get_by_role_and_label(Role::TextInput, SEARCH)
            .value()
            .as_deref(),
        Some("")
    );
    assert!(lists(harness, "Neuralwatt"));
    assert!(lists(harness, "Anthropic"));
}

#[test]
fn google_gemini_connects_by_its_catalog_id() {
    let Some(mut opened) = ai_settings() else {
        return;
    };
    let harness = &mut opened.harness;
    connect(harness, "Google Gemini", "sk-gemini");
    let google = choice(harness, "google");
    assert!(google.connected);
    let row = harness
        .state()
        .app()
        .ai_providers()
        .into_iter()
        .find(|row| Some(&row.id) == google.provider.as_ref())
        .expect("Google Gemini is set up");
    assert_eq!(row.kind, "gemini");
    assert!(harness.query_by_role(Role::Alert).is_none());
}

#[test]
fn opening_one_openai_compatible_provider_leaves_the_others_closed() {
    let Some(mut opened) = ai_settings() else {
        return;
    };
    let harness = &mut opened.harness;
    // Both speak OpenAI's interface.
    search(harness, "open");
    click_in(harness, (Role::Group, "OpenCode"), Role::Button, "OpenCode");
    let expanded = |harness: &Ui, name: &str| {
        harness
            .get_by_role_and_label(Role::Group, name)
            .get_by_role_and_label(Role::Button, name)
            .accesskit_node()
            .data()
            .is_expanded()
    };
    assert_eq!(expanded(harness, "OpenCode"), Some(true));
    assert_eq!(expanded(harness, "OpenAI"), Some(false));
    assert!(
        harness
            .get_by_role_and_label(Role::Group, "OpenAI")
            .query_by_role_and_label(Role::PasswordInput, "API key")
            .is_none()
    );
}

#[test]
fn local_or_custom_takes_only_an_address_a_model_and_for_a_custom_server_a_key() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    harness
        .state_mut()
        .app_mut()
        .open_settings_at("ai-providers");
    settle(harness);
    click_in(
        harness,
        (Role::Group, "Local or custom"),
        Role::Button,
        "Local or custom",
    );
    let form = || "Add a local or custom provider";
    let labels = |harness: &Ui| {
        texts(
            harness
                .get_by_role_and_label(Role::Form, form())
                .query_all(By::new().role(Role::Label)),
        )
    };
    let shown = labels(harness);
    assert!(shown.contains(&"Address".to_owned()), "{shown:?}");
    assert!(shown.contains(&"Model".to_owned()), "{shown:?}");
    assert!(
        shown.contains(&"Uses http://localhost:11434/v1/ when empty.".to_owned()),
        "{shown:?}"
    );
    // Ollama needs no key.
    assert!(
        harness
            .get_by_role_and_label(Role::Form, form())
            .query_by_role_and_label(Role::PasswordInput, "API key")
            .is_none()
    );
    click_in(
        harness,
        (Role::Form, form()),
        Role::RadioButton,
        "OpenAI-compatible",
    );
    for (role, field, text) in [
        (Role::TextInput, "Address", "https://models.example.com/v1/"),
        (Role::TextInput, "Model", "house-model"),
        (Role::PasswordInput, "API key", "sk-custom"),
    ] {
        type_in(harness, (Role::Form, form()), role, field, text);
    }
    let shown = labels(harness);
    for expected in ["Address", "Model", "API key"] {
        assert!(shown.contains(&expected.to_owned()), "{shown:?}");
    }
    click_in(harness, (Role::Form, form()), Role::Button, "Save provider");

    let custom = harness
        .state()
        .app()
        .ai_providers()
        .into_iter()
        .find(|row| row.name == "Custom")
        .expect("the custom provider is saved");
    assert_eq!(
        (
            custom.kind.as_str(),
            custom.model.as_str(),
            custom.endpoint.as_deref()
        ),
        (
            "openai",
            "house-model",
            Some("https://models.example.com/v1/")
        )
    );
    assert!(custom.has_key);
}

#[test]
fn lm_studio_appears_next_to_ollama_with_default_address_and_listed_models() {
    let Some(mut opened) = ai_settings() else {
        return;
    };
    *opened.provider.models.lock().unwrap() = Some(Ok(vec![
        "qwen2.5-7b-instruct".into(),
        "llama-3.2-3b-instruct".into(),
    ]));
    let harness = &mut opened.harness;

    // Searching "LM Studio" surfaces Local or custom.
    search(harness, "LM Studio");
    assert!(lists(harness, "Local or custom"));
    assert!(harness.query_by_label("No providers").is_none());

    click_in(
        harness,
        (Role::Group, "Local or custom"),
        Role::Button,
        "Local or custom",
    );
    let form = || "Add a local or custom provider";
    // Ollama, LM Studio, and OpenAI-compatible appear together in Server.
    harness
        .get_by_role_and_label(Role::Form, form())
        .get_by_role_and_label(Role::RadioButton, "Ollama");
    harness
        .get_by_role_and_label(Role::Form, form())
        .get_by_role_and_label(Role::RadioButton, "LM Studio");
    harness
        .get_by_role_and_label(Role::Form, form())
        .get_by_role_and_label(Role::RadioButton, "OpenAI-compatible");

    click_in(
        harness,
        (Role::Form, form()),
        Role::RadioButton,
        "LM Studio",
    );
    // Default address is filled in automatically.
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Form, form())
            .get_by_role_and_label(Role::TextInput, "Address")
            .value()
            .as_deref(),
        Some("http://localhost:1234/v1")
    );

    // Wait for LM Studio's models to load into the Model picker.
    wait_until(harness, |harness| {
        harness
            .get_by_role_and_label(Role::Form, form())
            .query_by_role_and_label(Role::ComboBox, "Model")
            .is_some()
    });
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Form, form())
            .get_by_role_and_label(Role::ComboBox, "Model")
            .value()
            .as_deref(),
        Some("qwen2.5-7b-instruct")
    );

    // Open the Model dropdown and pick the second listed model.
    click_in(harness, (Role::Form, form()), Role::ComboBox, "Model");
    harness
        .get_by_role_and_label(Role::MenuItem, "llama-3.2-3b-instruct")
        .click();
    settle(harness);
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Form, form())
            .get_by_role_and_label(Role::ComboBox, "Model")
            .value()
            .as_deref(),
        Some("llama-3.2-3b-instruct")
    );

    // Save without an API key.
    click_in(harness, (Role::Form, form()), Role::Button, "Save provider");
    let lm = harness
        .state()
        .app()
        .ai_providers()
        .into_iter()
        .find(|row| row.kind == app_core::LM_STUDIO_KIND)
        .expect("LM Studio provider is saved");
    assert_eq!(lm.name, "LM Studio");
    assert_eq!(lm.model, "llama-3.2-3b-instruct");
    assert_eq!(
        lm.endpoint.as_deref(),
        Some(app_core::LM_STUDIO_DEFAULT_ENDPOINT)
    );
    assert!(!lm.has_key);

    // Models section shows LM Studio with both discovered models listed.
    let lm_models = (Role::Group, "LM Studio models");
    click_in(harness, lm_models, Role::Button, "LM Studio");
    for model in ["llama-3.2-3b-instruct", "qwen2.5-7b-instruct"] {
        harness
            .get_by_role_and_label(lm_models.0, lm_models.1)
            .get_by_role_and_label(Role::Switch, model);
    }
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

/// Neuralwatt connected, with Settings open on the Orbs page.
fn neuralwatt_settings() -> Option<(Opened, String)> {
    let mut opened = opened()?;
    let id = opened
        .harness
        .state_mut()
        .app_mut()
        .connect_ai_provider("neuralwatt", "sk-neural")
        .unwrap();
    opened
        .harness
        .state_mut()
        .app_mut()
        .open_settings_at("ai-providers");
    settle(&mut opened.harness);
    Some((opened, id))
}

const NEURALWATT_MODELS: (Role, &str) = (Role::Group, "Neuralwatt models");

/// Whether Settings shows the switch for `model` on, and whether you can
/// flip it.
fn model_switch(harness: &Ui, model: &str) -> (bool, bool) {
    let node = harness
        .get_by_role_and_label(NEURALWATT_MODELS.0, NEURALWATT_MODELS.1)
        .get_by_role_and_label(Role::Switch, model);
    let node = node.accesskit_node();
    (
        node.toggled() == Some(egui::accesskit::Toggled::True),
        !node.is_disabled(),
    )
}

#[test]
fn a_models_switch_turns_it_off_and_on_and_the_providers_own_stays_on() {
    let Some((mut opened, id)) = neuralwatt_settings() else {
        return;
    };
    let harness = &mut opened.harness;
    let models = harness.state().app().ai_provider_models(&id);
    let own = models[0].clone();
    let other = models[2].clone();
    assert!(own.default);
    // Closed, its models don't show.
    assert!(
        harness
            .get_by_role_and_label(NEURALWATT_MODELS.0, NEURALWATT_MODELS.1)
            .query_by_role(Role::Switch)
            .is_none()
    );
    click_in(harness, NEURALWATT_MODELS, Role::Button, "Neuralwatt");
    // The provider's own model says so, and stays on.
    assert_eq!(model_switch(harness, &own.name), (true, false));
    assert!(
        harness
            .get_by_role_and_label(NEURALWATT_MODELS.0, NEURALWATT_MODELS.1)
            .query_by_label("Default")
            .is_some()
    );
    let was = other.enabled;
    assert_eq!(model_switch(harness, &other.name), (was, true));
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    click_in(harness, NEURALWATT_MODELS, Role::Switch, &other.name);
    assert_eq!(model_switch(harness, &other.name), (!was, true));
    let enabled = |harness: &Ui, model: &str| {
        harness
            .state()
            .app()
            .ai_provider_models(&id)
            .into_iter()
            .find(|listed| listed.id == model)
            .unwrap()
            .enabled
    };
    assert_eq!(enabled(harness, &other.id), !was);
    let picker = |harness: &Ui| -> bool {
        harness
            .state()
            .app()
            .ai_models()
            .unwrap()
            .into_iter()
            .any(|model| model.id == other.id)
    };
    assert_eq!(picker(harness), !was);

    click_in(harness, NEURALWATT_MODELS, Role::Switch, &other.name);
    assert_eq!(model_switch(harness, &other.name), (was, true));
    assert_eq!(enabled(harness, &other.id), was);
    assert_eq!(picker(harness), was);
}

#[test]
fn turn_all_off_leaves_the_providers_own_model_and_turn_all_on_brings_back_the_rest() {
    let Some((mut opened, id)) = neuralwatt_settings() else {
        return;
    };
    let harness = &mut opened.harness;
    let on = |harness: &Ui| -> Vec<bool> {
        harness
            .state()
            .app()
            .ai_provider_models(&id)
            .into_iter()
            .map(|model| model.enabled)
            .collect()
    };
    click_in(harness, NEURALWATT_MODELS, Role::Button, "More");
    harness
        .get_by_role_and_label(Role::MenuItem, "Turn all on")
        .click();
    settle(harness);
    assert!(on(harness).iter().all(|on| *on));

    click_in(harness, NEURALWATT_MODELS, Role::Button, "More");
    harness
        .get_by_role_and_label(Role::MenuItem, "Turn all off")
        .click();
    settle(harness);
    let after = on(harness);
    assert!(after[0] && after[1..].iter().all(|on| !on), "{after:?}");
}

#[test]
fn search_models_shows_the_matching_models_of_every_provider() {
    let Some((mut opened, id)) = neuralwatt_settings() else {
        return;
    };
    let harness = &mut opened.harness;
    let models = harness.state().app().ai_provider_models(&id);
    let wanted = models[1].clone();
    harness
        .get_by_role_and_label(Role::TextInput, "Search models")
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(Role::TextInput, "Search models")
        .type_text(&wanted.name.to_uppercase());
    settle(harness);
    // The provider opens on its match; Local has none and leaves. Only
    // rows in view draw, so scroll there.
    harness
        .get_by_role_and_label(NEURALWATT_MODELS.0, NEURALWATT_MODELS.1)
        .get_by_role_and_label(Role::Button, "Neuralwatt")
        .scroll_to_me();
    settle(harness);
    assert!(model_switch(harness, &wanted.name).1);
    let switches = harness
        .get_by_role_and_label(NEURALWATT_MODELS.0, NEURALWATT_MODELS.1)
        .query_all_by_role(Role::Switch)
        .count();
    let matching = models
        .iter()
        .filter(|model| {
            format!("{} {}", model.name, model.id)
                .to_lowercase()
                .contains(&wanted.name.to_lowercase())
        })
        .count();
    assert_eq!(switches, matching);
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Local models")
            .is_none()
    );

    harness
        .get_by_role_and_label(Role::TextInput, "Search models")
        .type_text("no such model");
    settle(harness);
    assert!(harness.query_by_label("No models").is_some());
}

/// A provider whose first answer asks to call the Tasks tool `tool` with
/// `arguments`, and whose later answers say Done.
struct CallsTool {
    requests: AtomicUsize,
    tool: &'static str,
    arguments: serde_json::Value,
}

impl AiStreamer for CallsTool {
    fn stream(
        &self,
        _request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let first = self.requests.fetch_add(1, Ordering::SeqCst) == 0;
        let arguments = self.arguments.clone();
        let name = self.tool.to_owned();
        Box::pin(async move {
            let events = if first {
                vec![Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: vec![AiToolCall {
                        call_id: "call_1".into(),
                        name,
                        arguments,
                    }],
                })]
            } else {
                vec![
                    Ok(AiProviderStreamEvent::TextDelta("Done.".into())),
                    Ok(AiProviderStreamEvent::Completed {
                        usage: None,
                        stop_reason: None,
                        tool_calls: Vec::new(),
                    }),
                ]
            };
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

struct Tooled {
    harness: Ui,
    provider: Arc<CallsTool>,
    workspace: std::path::PathBuf,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

const NOTE_PATH: &str = "Notes/Water the tomatoes.md";

/// A workspace with the Chat plugin on and the provider Local set up,
/// opened on the AI page, with the message sent that makes the model ask
/// to write the note Water the tomatoes, once Noura asks.
fn asking_for_a_tool() -> Option<Tooled> {
    asking_with(serde_json::json!({
        "path": NOTE_PATH,
        "content": "Twice a week.",
    }))
}

/// As [`asking_for_a_tool`], with the model asking to write a note with
/// `arguments`.
fn asking_with(arguments: serde_json::Value) -> Option<Tooled> {
    let mut tooled = calling("write", arguments, true)?;
    wait_until(&mut tooled.harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
            .is_some()
    });
    Some(tooled)
}

/// A workspace with the Chat plugin on, the provider Local set up, and
/// Ask before the AI changes your workspace as `ask` says, opened on the
/// AI page, with the message sent that makes the model call `tool` with
/// `arguments`.
fn calling(tool: &'static str, arguments: serde_json::Value, ask: bool) -> Option<Tooled> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let workspace = parent.path().join("Garden");
    create_workspace(app_data.path(), &workspace);
    std::fs::create_dir_all(workspace.join("Notes")).unwrap();
    std::fs::write(workspace.join("Notes/Garden.md"), "Tomatoes.\n").unwrap();
    plugins::install_shipped(app_data.path(), parent.path(), &[CHAT], true)?;
    set_up_provider(app_data.path());
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    let provider = Arc::new(CallsTool {
        requests: AtomicUsize::new(0),
        tool,
        arguments,
    });
    let app = harness.state_mut().app_mut();
    app.set_ai_client(provider.clone());
    app.set_ai_asks_before_changes(ask).unwrap();
    settle(&mut harness);
    open_page(&mut harness, "Chat");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, MESSAGE)
            .is_some()
    });
    send(&mut harness, "Add a note to water the tomatoes");
    Some(Tooled {
        harness,
        provider,
        workspace,
        _folders: (app_data, parent),
    })
}

/// The approval sheet before a call to write `NOTE_PATH`.
const TOOL_PROMPT: &str = "Change Notes/Water the tomatoes.md";

/// The approval sheet: its title is the action in the kernel's words,
/// with the Orb and the run under it, then the call's content. It opens
/// on Deny, Escape denies, and the call shows as a row that says so.
#[test]
fn noura_s_tool_prompt_names_the_action_and_escape_denies() {
    let Some(mut tooled) = asking_for_a_tool() else {
        return;
    };
    let harness = &mut tooled.harness;
    let dialog = harness.get_by_role_and_label(Role::AlertDialog, TOOL_PROMPT);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    let shown = texts(dialog.query_all(By::new().role(Role::Label)));
    assert_eq!(
        shown,
        [
            TOOL_PROMPT,
            "Noura · Add a note to water the tomatoes",
            "Twice a week.",
        ],
    );
    dialog.get_by_role_and_label(Role::Button, "Deny");
    dialog.get_by_role_and_label(Role::Button, "Allow");
    assert_eq!(focused(harness).as_deref(), Some("Deny"));

    press(harness, Key::Escape);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
            .is_none()
            && all_labels(harness).contains(&"Done.".to_owned())
    });
    // The call shows as a quiet row that says you denied it, and opens to
    // say what that did and what the model asked for.
    let row_label = "Writing Notes/Water the tomatoes.md";
    let row = harness.get_by_role_and_label(Role::Button, row_label);
    assert_eq!(
        row.accesskit_node().description().as_deref(),
        Some("Denied")
    );
    assert_eq!(row.accesskit_node().data().is_expanded(), Some(false));
    assert!(!all_labels(harness).contains(&"You denied this call, so it didn't run.".to_owned()));
    row.click();
    settle(harness);
    assert!(all_labels(harness).contains(&"You denied this call, so it didn't run.".to_owned()));
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, row_label)
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    assert!(!tooled.workspace.join(NOTE_PATH).exists());
    assert_eq!(tooled.provider.requests.load(Ordering::SeqCst), 2);
}

/// The approval records in `workspace`, as text.
fn approval_records(workspace: &std::path::Path) -> Vec<String> {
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

/// A click outside the sheet denies the call.
#[test]
fn a_click_outside_the_sheet_denies() {
    let Some(mut tooled) = asking_for_a_tool() else {
        return;
    };
    let harness = &mut tooled.harness;
    let sheet = harness
        .get_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
        .rect();
    let at = egui::pos2(sheet.center().x, (sheet.top() - 40.0).max(4.0));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
            .is_none()
            && all_labels(harness).contains(&"Done.".to_owned())
    });
    assert!(!tooled.workspace.join(NOTE_PATH).exists());
    assert!(approval_records(&tooled.workspace).is_empty());
}

/// Wait until the chat shows the model's last answer, Done., with the
/// tool call `row` as a completed activity row, and Noura never asked.
fn ran_without_a_prompt(harness: &mut Ui, row: &str) {
    wait_until(harness, |harness| {
        assert!(
            harness
                .query_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
                .is_none(),
            "Noura asks about nothing"
        );
        all_labels(harness).contains(&"Done.".to_owned())
    });
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Button, row)
            .accesskit_node()
            .description()
            .as_deref(),
        Some("Done")
    );
}

#[test]
fn by_default_a_read_only_tool_runs_without_a_prompt() {
    let Some(mut tooled) = calling(
        "read",
        serde_json::json!({ "path": "Notes/Garden.md" }),
        true,
    ) else {
        return;
    };
    assert!(tooled.harness.state().app().ai_asks_before_changes());
    ran_without_a_prompt(&mut tooled.harness, "Read Notes/Garden.md");
    assert_eq!(tooled.provider.requests.load(Ordering::SeqCst), 2);
}

#[test]
fn with_asking_off_a_write_tool_runs_without_a_prompt_and_shows_what_it_did() {
    let arguments = serde_json::json!({
        "path": NOTE_PATH,
        "content": "Twice a week.\n",
    });
    let Some(mut tooled) = calling("write", arguments, false) else {
        return;
    };
    ran_without_a_prompt(&mut tooled.harness, "Created Notes/Water the tomatoes.md");
    assert!(tooled.workspace.join(NOTE_PATH).exists());
}

#[test]
fn undo_run_shows_under_a_run_that_changed_files_and_reverses_it() {
    let arguments = serde_json::json!({
        "path": NOTE_PATH,
        "content": "Twice a week.\n",
    });
    let Some(mut tooled) = calling("write", arguments, false) else {
        return;
    };
    ran_without_a_prompt(&mut tooled.harness, "Created Notes/Water the tomatoes.md");
    let note = tooled.workspace.join(NOTE_PATH);
    assert!(note.exists());
    let harness = &mut tooled.harness;
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Undo run")
            .is_some()
    });
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    harness
        .get_by_role_and_label(Role::Button, "Undo run")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Undone".to_owned())
            && harness
                .query_by_role_and_label(Role::Button, "Undo run")
                .is_none()
    });
    assert!(!note.exists());
}

#[test]
fn an_undo_names_the_files_that_changed_after_the_run() {
    let arguments = serde_json::json!({
        "path": NOTE_PATH,
        "content": "Twice a week.\n",
    });
    let Some(mut tooled) = calling("write", arguments, false) else {
        return;
    };
    ran_without_a_prompt(&mut tooled.harness, "Created Notes/Water the tomatoes.md");
    let harness = &mut tooled.harness;
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Undo run")
            .is_some()
    });
    // You change the note in another app after the run.
    let note = tooled.workspace.join(NOTE_PATH);
    let mut text = std::fs::read_to_string(&note).unwrap();
    text.push_str("Check soil first.\n");
    std::fs::write(&note, &text).unwrap();

    let harness = &mut tooled.harness;
    harness
        .get_by_role_and_label(Role::Button, "Undo run")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        all_labels(harness).contains(&format!("Kept {NOTE_PATH}: it changed after the run."))
    });
    assert!(all_labels(harness).contains(&"Undone".to_owned()));
    assert_eq!(std::fs::read_to_string(&note).unwrap(), text);
}

#[test]
fn tab_and_enter_allow_the_call_once() {
    let Some(mut tooled) = asking_for_a_tool() else {
        return;
    };
    let harness = &mut tooled.harness;
    assert_eq!(focused(harness).as_deref(), Some("Deny"));

    press(harness, Key::Tab);
    assert_eq!(focused(harness).as_deref(), Some("Allow"));
    press(harness, Key::Enter);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
            .is_none()
            && all_labels(harness).contains(&"Done.".to_owned())
    });
    assert!(tooled.workspace.join(NOTE_PATH).exists());
}

/// A model that answers from your notes: it searches them for
/// `Thursday review`, reads the first hit by its path, and answers with
/// the line of the note that says what was decided.
#[derive(Default)]
struct ReadsNotes {
    requests: AtomicUsize,
    /// Whether every request offered the note tools.
    offered: AtomicBool,
}

impl AiStreamer for ReadsNotes {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let first = self.requests.fetch_add(1, Ordering::SeqCst) == 0;
        let offers = ["read", "write", "edit", "ask", "bash", "bash_poll"]
            .iter()
            .all(|name| request.tools.iter().any(|tool| tool.name == *name));
        if first {
            self.offered.store(offers, Ordering::SeqCst);
        } else if !offers {
            self.offered.store(false, Ordering::SeqCst);
        }
        // The newest tool result, as JSON.
        let result = request
            .messages
            .iter()
            .flat_map(|message| &message.content)
            .rev()
            .find_map(|part| match part {
                app_core::ai_client::AiContentPart::ToolResult { content, .. } => {
                    serde_json::from_str::<serde_json::Value>(content).ok()
                }
                _ => None,
            });
        let call = |name: &str, arguments: serde_json::Value| AiProviderStreamEvent::Completed {
            usage: None,
            stop_reason: None,
            tool_calls: vec![AiToolCall {
                call_id: format!("call_{name}"),
                name: name.into(),
                arguments,
            }],
        };
        let events = match result {
            None => vec![Ok(call(
                "read",
                serde_json::json!({ "path": "Meetings/Thursday review.md" }),
            ))],
            Some(read) => {
                let decided = read["body"]
                    .as_str()
                    .unwrap_or_default()
                    .lines()
                    .find(|line| line.contains("decided"))
                    .unwrap_or("The note says nothing.")
                    .to_owned();
                vec![
                    Ok(AiProviderStreamEvent::TextDelta(decided)),
                    Ok(AiProviderStreamEvent::Completed {
                        usage: None,
                        stop_reason: None,
                        tool_calls: Vec::new(),
                    }),
                ]
            }
        };
        Box::pin(async move {
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

#[test]
fn a_chat_answers_from_a_note_it_searched_for_and_read_without_a_prompt() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let workspace = parent.path().join("Garden");
    create_workspace(app_data.path(), &workspace);
    let note = "# Thursday review\n\nWe decided to ship the website relaunch on May 4.\n";
    std::fs::create_dir_all(workspace.join("Meetings")).unwrap();
    std::fs::write(workspace.join("Meetings/Thursday review.md"), note).unwrap();
    if plugins::install_shipped(app_data.path(), parent.path(), &[CHAT, ORBS], true).is_none() {
        return;
    }
    set_up_provider(app_data.path());
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    let provider = Arc::new(ReadsNotes::default());
    harness
        .state_mut()
        .app_mut()
        .set_ai_client(provider.clone());
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .set_ai_suggestions(false)
        .unwrap();
    open_page(&mut harness, "Chat");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, MESSAGE)
            .is_some()
    });

    send(&mut harness, "What did we decide in Thursday's review?");
    wait_until(&mut harness, |harness| {
        all_labels(harness)
            .contains(&"We decided to ship the website relaunch on May 4.".to_owned())
    });
    assert!(
        harness
            .query_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
            .is_none()
    );
    assert_eq!(provider.requests.load(Ordering::SeqCst), 2);
    assert!(provider.offered.load(Ordering::SeqCst));
    // Each call shows as a quiet row that says it ran.
    let title = "Read Meetings/Thursday review.md";
    let row = harness.get_by_role_and_label(Role::Button, title);
    assert_eq!(
        row.accesskit_node().description().as_deref(),
        Some("Done"),
        "{title}"
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(workspace.join("Meetings/Thursday review.md")).unwrap(),
        note
    );
}

#[test]
fn a_long_input_scrolls_and_keeps_deny_and_allow_once_in_view() {
    let body = "Water the tomatoes at dawn, before the sun reaches the bed. ".repeat(120);
    let Some(mut tooled) = asking_with(serde_json::json!({
        "path": NOTE_PATH,
        "content": body,
    })) else {
        return;
    };
    let harness = &mut tooled.harness;
    let dialog = harness.get_by_role_and_label(Role::AlertDialog, TOOL_PROMPT);
    assert!(
        texts(dialog.query_all(By::new().role(Role::Label)))
            .iter()
            .any(|label| label.contains(&body)),
        "the whole input stays readable"
    );
    // The window is 700 points tall.
    for button in ["Deny", "Allow"] {
        let rect = dialog.get_by_role_and_label(Role::Button, button).rect();
        assert!(rect.max.y <= 700.0, "{button} at {rect:?}");
    }
    assert_eq!(focused(harness).as_deref(), Some("Deny"));
}

/// Disconnect the only provider, Local.
fn disconnect(harness: &mut Ui) {
    let app = harness.state_mut().app_mut();
    let id = app.ai_providers()[0].id.clone();
    app.remove_ai_provider(&id).unwrap();
    settle(harness);
}

/// Connect the provider Local.
fn connect_local(harness: &mut Ui) {
    let app = harness.state_mut().app_mut();
    app.save_ai_provider(app_core::AiProviderInput {
        id: None,
        name: "Local".into(),
        kind: "ollama".into(),
        model: "llama3".into(),
        endpoint: None,
        enabled: true,
        key: None,
        context_window: None,
        shown_models: None,
        hidden_models: None,
    })
    .unwrap();
    settle(harness);
}

/// Without a provider, a chat with messages keeps its box and what you
/// wrote in it, until you connect one.
#[test]
fn a_chat_with_messages_keeps_its_box_while_no_provider_is_connected() {
    const UNCONNECTED: &str = "No provider connected";
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    send(harness, "When do seeds sprout?");
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"sprout".to_owned())
    });
    harness.get_by_role_and_label(Role::Button, "Stop").click();
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Stopped.".to_owned())
    });
    let before = harness.get_by_role_and_label(Role::Form, MESSAGE).rect();
    write(harness, "And tomatoes?");

    disconnect(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, UNCONNECTED)
            .is_some()
    });
    let text = |harness: &Ui, label: &str| {
        harness
            .get_by_role_and_label(Role::MultilineTextInput, label)
            .value()
    };
    assert_eq!(text(harness, UNCONNECTED).as_deref(), Some("And tomatoes?"));
    let form = harness.get_by_role_and_label(Role::Form, UNCONNECTED);
    assert_eq!(form.rect(), before, "the box stays where it was");
    form.get_by_role_and_label(Role::Button, "Connect a provider");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Sign in with ChatGPT")
            .is_none()
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Send leads to the providers too, and loses nothing.
    harness.get_by_role_and_label(Role::Button, "Send").click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some()
    });
    connect_local(harness);
    harness.state_mut().app_mut().close_settings();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, MESSAGE)
            .is_some()
    });
    assert_eq!(text(harness, MESSAGE).as_deref(), Some("And tomatoes?"));
}

/// When the provider you chose for chats is gone and another is
/// connected, the box asks for a model and keeps what you wrote.
#[test]
fn a_chat_whose_provider_is_gone_asks_for_another_model() {
    let Some(mut opened) =
        opened_choosing(Some(r#"{ "provider": "gone", "model": "gone-model" }"#))
    else {
        return;
    };
    let harness = &mut opened.harness;
    let picker = |harness: &Ui, label: &str| {
        harness
            .query_by_role_and_label(Role::ComboBox, label)
            .is_some()
    };
    assert!(picker(harness, "Choose a model"));
    send(harness, "When do seeds sprout?");
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Choose a model to continue.".to_owned())
    });
    wait_until(harness, |harness| {
        written(harness) == "When do seeds sprout?"
    });
    assert_eq!(opened.provider.requests.load(Ordering::SeqCst), 0);

    // Once no provider is left, the next one you connect just answers.
    let harness = &mut opened.harness;
    disconnect(harness);
    connect_local(harness);
    wait_until(harness, |harness| picker(harness, "Model"));
}

#[test]
fn without_a_provider_the_page_offers_open_ai_settings_which_opens_settings_on_ai() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    if plugins::install_shipped(app_data.path(), parent.path(), &[CHAT, ORBS], true).is_none() {
        return;
    }
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    open_page(&mut harness, "Chat");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Other providers")
            .is_some()
    });
    harness.get_by_label("Connect a provider");
    harness.get_by_role_and_label(Role::Button, "Sign in with ChatGPT");

    harness
        .get_by_role_and_label(Role::Button, "Other providers")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some()
    });
    // Chat opens its own page in Plugins, with Orbs on too.
    let settings = harness.state().app().settings().unwrap().clone();
    assert_eq!(settings.section, app_core::settings_section::PLUGINS);
    assert_eq!(settings.plugin_details.as_deref(), Some("chat"));
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Group, "OpenAI");
    harness.get_by_role_and_label(Role::Group, "Web search");
}

/// Continue with ChatGPT in the OpenAI row: the browser opens on the
/// sign-in, the notice says once that Noura uses your plan, the row says
/// the plan answers, and Sign out brings the button back.
#[test]
fn continue_with_chatgpt_uses_your_plan_and_sign_out_ends_it() {
    let fake = app_core::chatgpt_fake::FakeOpenAi::start();
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    if plugins::install_shipped(app_data.path(), parent.path(), &[CHAT, ORBS], true).is_none() {
        return;
    }
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system.clone());
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .set_chatgpt_endpoints(fake.endpoints.clone());
    harness
        .state_mut()
        .app_mut()
        .open_settings_at("ai-providers");
    settle(&mut harness);
    let openai = (Role::Group, "OpenAI");
    click_in(&mut harness, openai, Role::Button, "OpenAI");
    // Settings says which plans OpenAI shares before you sign in.
    let plans = texts(
        harness
            .get_by_role_and_label(Role::Group, "ChatGPT plan")
            .query_all(By::new().role(Role::Label)),
    );
    assert!(
        plans.contains(&"Needs ChatGPT Plus or Pro.".to_owned()),
        "{plans:?}"
    );
    click_in(&mut harness, openai, Role::Button, "Sign in with ChatGPT");

    let browse = format!("browse {}", fake.endpoints.issuer);
    let opened = |system: &FakeSystem| {
        system
            .calls
            .lock()
            .unwrap()
            .iter()
            .find_map(|call| {
                call.strip_prefix("browse ")
                    .filter(|_| call.starts_with(&browse))
            })
            .map(str::to_owned)
    };
    wait_until(&mut harness, |_| opened(&system).is_some());
    wait_until(&mut harness, |harness| {
        all_labels(harness)
            .iter()
            .any(|label| label == "Finish in your browser.")
    });
    assert_eq!(fake.come_back(&opened(&system).unwrap()), 200);

    let notice = "You\u{2019}re using your ChatGPT plan";
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, notice)
            .is_some()
    });
    harness
        .get_by_role_and_label(Role::Dialog, notice)
        .get_by_role_and_label(Role::Button, "Got it")
        .click();
    settle(&mut harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, notice)
            .is_none()
    );
    assert!(harness.state().app().chatgpt_status().signed_in);

    let plan = harness.get_by_role_and_label(Role::Group, "ChatGPT plan");
    let shown = texts(plan.query_all(By::new().role(Role::Label)));
    assert!(
        shown.contains(&"Using ChatGPT plan".to_owned()),
        "{shown:?}"
    );
    assert!(
        !shown.contains(&"Needs ChatGPT Plus or Pro.".to_owned()),
        "{shown:?}"
    );
    assert!(
        shown.contains(&app_core::chatgpt_fake::EMAIL.to_owned()),
        "{shown:?}"
    );
    let row = texts(
        harness
            .get_by_role_and_label(Role::Group, "OpenAI")
            .query_all(By::new().role(Role::Label)),
    );
    assert!(row.contains(&"ChatGPT plan".to_owned()), "{row:?}");
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    click_in(
        &mut harness,
        (Role::Group, "ChatGPT plan"),
        Role::Button,
        "Sign out",
    );
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Sign in with ChatGPT")
            .is_some()
    });
    assert_eq!(fake.state().revoked.len(), 1);
    // The tokens never reach a label.
    assert!(
        all_labels(&harness)
            .iter()
            .all(|label| !label.contains("access_1") && !label.contains("refresh_1"))
    );
}

/// With the AI plugin gone, Transcription, which asks the AI providers
/// for its summaries, holds their settings on its page in Plugins, and
/// Search settings finds them as AI.
#[test]
fn transcription_holds_the_ai_settings_while_the_ai_plugin_is_gone() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    if plugins::install_shipped(app_data.path(), parent.path(), &[TRANSCRIPTION], true).is_none() {
        return;
    }
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    harness.state_mut().app_mut().open_settings_at("plugins");
    settle(&mut harness);
    let nav = harness.get_by_role_and_label(Role::Navigation, "Settings sections");
    assert!(nav.query_by_role_and_label(Role::Button, "AI").is_none());

    harness
        .get_by_role_and_label(Role::Button, "Transcription settings")
        .click_accesskit();
    settle(&mut harness);
    harness.get_by_role_and_label(Role::Group, "OpenAI");
    harness.get_by_role_and_label(Role::Group, "Anthropic");
    // Shared AI and web search settings appear on every plugin that uses AI.
    harness.get_by_role_and_label(Role::Group, "Web search");

    // Search settings finds the AI settings, and choosing them opens the
    // same page in Plugins.
    harness.state_mut().app_mut().show_plugin_details(None);
    harness.state_mut().app_mut().set_settings_query("api keys");
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "AI providers")
        .click_accesskit();
    settle(&mut harness);
    let settings = harness.state().app().settings().unwrap();
    assert_eq!(settings.section, app_core::settings_section::PLUGINS);
    assert_eq!(settings.plugin_details.as_deref(), Some("transcription"));
    harness.get_by_role_and_label(Role::Group, "OpenAI");
    harness.get_by_role_and_label(Role::Group, "Web search");
}

#[test]
fn the_chat_names_the_agents_md_files_a_run_loaded_in_one_closed_row() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let workspace = parent.path().join("Garden");
    create_workspace(app_data.path(), &workspace);
    // Past 32 KiB, so Noura cuts it to fit.
    std::fs::write(workspace.join("AGENTS.md"), "Keep it short. ".repeat(3_000)).unwrap();
    std::fs::write(app_data.path().join("AGENTS.md"), "Sign as Ana.\n").unwrap();
    if plugins::install_shipped(app_data.path(), parent.path(), &[CHAT, ORBS], true).is_none() {
        return;
    }
    set_up_provider(app_data.path());
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    let provider = Arc::new(Waiting::default());
    harness
        .state_mut()
        .app_mut()
        .set_ai_client(provider.clone());
    settle(&mut harness);
    open_page(&mut harness, "Chat");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, MESSAGE)
            .is_some()
    });

    send(&mut harness, "Plan the garden");
    let row = "Read Global AGENTS.md, AGENTS.md";
    wait_until(&mut harness, |harness| {
        harness.query_by_role_and_label(Role::Button, row).is_some()
    });
    let node = harness.get_by_role_and_label(Role::Button, row);
    assert_eq!(node.accesskit_node().data().is_expanded(), Some(false));
    assert!(!all_labels(&harness).contains(&"Cut to fit: AGENTS.md".to_owned()));

    harness.get_by_role_and_label(Role::Button, row).click();
    settle(&mut harness);
    assert!(all_labels(&harness).contains(&"Cut to fit: AGENTS.md".to_owned()));
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness.get_by_role_and_label(Role::Button, "Stop").click();
    settle(&mut harness);
}

/// A provider that asks to list the notes in answer to its first 52
/// requests, then says Done. It counts the run's own steps, not the
/// summaries Noura asks for, without tools, to fit the model's window.
#[derive(Default)]
struct ListsOnAndOn {
    requests: AtomicUsize,
}

impl AiStreamer for ListsOnAndOn {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let index = if request.tools.is_empty() {
            usize::MAX
        } else {
            self.requests.fetch_add(1, Ordering::SeqCst)
        };
        Box::pin(async move {
            let events = if index < 52 {
                vec![Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: vec![AiToolCall {
                        call_id: format!("call_{index}"),
                        name: "read".into(),
                        arguments: serde_json::json!({ "path": format!("Notes/Missing {index}.md") }),
                    }],
                })]
            } else {
                vec![
                    Ok(AiProviderStreamEvent::TextDelta("Done.".into())),
                    Ok(AiProviderStreamEvent::Completed {
                        usage: None,
                        stop_reason: None,
                        tool_calls: Vec::new(),
                    }),
                ]
            };
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

/// Step frames until `done` holds, for up to three minutes, then settle:
/// fifty rounds write their files slowly on some runners.
fn wait_long(harness: &mut Ui, done: impl Fn(&Ui) -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    while !done(harness) {
        assert!(
            std::time::Instant::now() < deadline,
            "the window never got there: {:?}",
            all_labels(harness)
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
        harness.step();
    }
    settle(harness);
}

/// A model whose program isn't running until `running` says so.
#[derive(Default)]
pub(crate) struct Stopped {
    running: std::sync::atomic::AtomicBool,
}

impl Stopped {
    pub(crate) fn run(&self) {
        self.running.store(true, Ordering::SeqCst);
    }
}

impl AiStreamer for Stopped {
    fn stream(
        &self,
        _: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let running = self.running.load(Ordering::SeqCst);
        Box::pin(async move {
            if !running {
                return Err(app_core::ai_client::CoreError::new(
                    "provider_not_running",
                    app_core::ai_client::ErrorCategory::Provider,
                    "The provider's program isn't running",
                    "ai_stream",
                ));
            }
            let events = vec![
                Ok(AiProviderStreamEvent::TextDelta("In April.".to_owned())),
                Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: Vec::new(),
                }),
            ];
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

#[test]
fn a_model_that_isn_t_running_is_named_and_your_next_message_asks_it() {
    let Some(mut opened) = opened() else {
        return;
    };
    let model = Arc::new(Stopped::default());
    let harness = &mut opened.harness;
    harness.state_mut().app_mut().set_ai_client(model.clone());
    send(harness, "When do beans sprout?");
    let said = "Ollama isn't running on this computer, so start it before your next message.";
    let said_once = |harness: &Ui| {
        let labels = all_labels(harness);
        labels.iter().filter(|label| label.contains(said)).count() == 1
    };
    wait_until(harness, said_once);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Try again")
            .is_none()
    );

    model.run();
    send(harness, "And now?");
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"In April.".to_owned())
    });
    // The failed answer is history now, so it only says what happened.
    let past = "Ollama wasn't running on this computer.";
    let labels = all_labels(harness);
    assert_eq!(
        labels
            .iter()
            .filter(|label| label.contains("Ollama"))
            .count(),
        1,
        "{labels:?}"
    );
    assert!(
        labels.iter().any(|label| label.contains(past)),
        "{labels:?}"
    );
    assert!(
        !labels
            .iter()
            .any(|label| label.contains("before your next message")),
        "{labels:?}"
    );
}

/// A model that refuses with `code` until switched to work.
struct Refuses {
    code: &'static str,
    working: AtomicBool,
}

impl AiStreamer for Refuses {
    fn stream(
        &self,
        _: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let working = self.working.load(Ordering::SeqCst);
        let code = self.code;
        Box::pin(async move {
            if !working {
                return Err(app_core::ai_client::CoreError::new(
                    code,
                    app_core::ai_client::ErrorCategory::Provider,
                    "The provider refused the request",
                    "ai_stream",
                ));
            }
            let events = vec![
                Ok(AiProviderStreamEvent::TextDelta("In April.".to_owned())),
                Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: Vec::new(),
                }),
            ];
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

/// The answer that just failed says what to do and links to Manage usage;
/// once another answer follows, it only says what happened.
#[test]
fn a_live_failed_message_keeps_its_next_step_and_link_but_history_only_says_what_happened() {
    let Some(mut opened) = opened() else {
        return;
    };
    let harness = &mut opened.harness;
    let model = Arc::new(Refuses {
        code: "provider_plan_limit",
        working: AtomicBool::new(false),
    });
    harness.state_mut().app_mut().set_ai_client(model.clone());
    send(harness, "Plan the beds.");
    let live = "Noura used its share of your ChatGPT plan, so check Manage usage below.";
    wait_until(harness, |harness| {
        all_labels(harness).contains(&live.to_owned())
    });
    harness.get_by_role_and_label(Role::Link, "Manage usage");

    model.working.store(true, Ordering::SeqCst);
    send(harness, "And now?");
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"In April.".to_owned())
    });
    let labels = all_labels(harness);
    assert!(
        labels.contains(&"Noura used its share of your ChatGPT plan.".to_owned()),
        "{labels:?}"
    );
    assert!(
        !labels
            .iter()
            .any(|label| label.contains("Manage usage") || label.contains("below")),
        "{labels:?}"
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Link, "Manage usage")
            .is_none()
    );
}

#[test]
fn continue_lets_a_run_that_reached_its_limit_go_on() {
    let Some(mut opened) = opened() else {
        return;
    };
    let provider = Arc::new(ListsOnAndOn::default());
    opened
        .harness
        .state_mut()
        .app_mut()
        .set_ai_client(provider.clone());
    let harness = &mut opened.harness;

    send(harness, "List my notes until I stop you.");
    wait_long(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Continue")
            .is_some()
    });
    assert_eq!(provider.requests.load(Ordering::SeqCst), 50);
    assert!(
        all_labels(harness)
            .contains(&"Stopped after 50 steps. Continue for up to 50 more.".to_owned()),
        "{:?}",
        all_labels(harness)
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // The page says it once.
    harness
        .get_by_role_and_label(Role::Button, "Continue")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Done.".to_owned())
            && harness
                .query_by_role_and_label(Role::Button, "Continue")
                .is_none()
    });
    assert_eq!(provider.requests.load(Ordering::SeqCst), 53);
}
