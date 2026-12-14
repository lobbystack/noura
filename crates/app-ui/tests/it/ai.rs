//! The AI page, Noura's tool prompt and the AI providers section of
//! Settings through AccessKit: an answer streaming in shows as Markdown,
//! Stop ends it, a message goes out without a prompt, the tool prompt
//! names the tool, its plugin and its input and starts on Deny, the
//! provider form labels each field and hides the key, and each model's
//! switch turns it on and off.

use crate::support;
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
        AiProviderEventStream, AiProviderStreamEvent, AiStreamer, AiToolCall,
        ResolvedAiStreamRequest, Result,
    },
};
use egui::{Key, accesskit::Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use futures::StreamExt;
use support::{
    FakePicker, FakeSystem, create_workspace, harness_with,
    kit::{Ui, focused, open_orb},
    plugins::{self, AI, TASKS, TRANSCRIPTION},
    press, set_up_provider, settle, wait_until,
};

/// The default Orb's message box.
const MESSAGE: &str = "Message Noura";

/// A provider that streams one piece of text, then waits until Noura
/// cancels the request.
#[derive(Default)]
struct Waiting {
    requests: AtomicUsize,
    dropped: Arc<AtomicBool>,
}

struct Dropped(Arc<AtomicBool>);

impl Drop for Dropped {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl AiStreamer for Waiting {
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
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    plugins::install_shipped(app_data.path(), parent.path(), &[AI], true)?;
    set_up_provider(app_data.path());
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    let provider = Arc::new(Waiting::default());
    harness
        .state_mut()
        .app_mut()
        .set_ai_client(provider.clone());
    settle(&mut harness);
    open_orb(&mut harness, "Noura");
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
    // The partial answer stays.
    assert!(all_labels(harness).contains(&"sprout".to_owned()));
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
        .page("plugin:ai:ai")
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
    // The model lives in the Orb's panel, not in the message box.
    let form = harness.get_by_role_and_label(Role::Form, MESSAGE);
    assert!(form.query_by_role(Role::ComboBox).is_none());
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

/// Open the open Orb's side panel from the pill with its name.
fn open_panel(harness: &mut Ui, name: &str) {
    let pill = harness.get_by_role_and_label(Role::Button, name);
    if pill.accesskit_node().data().is_expanded() != Some(true) {
        pill.click();
        settle(harness);
    }
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Complementary, name)
            .is_some()
    });
}

#[test]
fn a_chat_renames_and_expires_from_its_menu_in_the_default_orbs_panel() {
    let Some(mut opened) = opened() else {
        return;
    };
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
    open_panel(harness, "Noura");
    let chats = || (Role::ListBox, "Chats");
    // Once the stopped answer is written, the chat stays as the menu saw it.
    wait_until(harness, |harness| {
        all_labels(harness).contains(&"Stopped.".to_owned())
            && harness
                .query_by_role_and_label(chats().0, chats().1)
                .is_some()
    });
    let title = labels_of(harness, chats());
    assert_eq!(title.len(), 1, "{title:?}");

    // Pointing at the chat shows the button that opens its menu.
    harness
        .get_by_role_and_label(chats().0, chats().1)
        .get_by_role_and_label(Role::ListBoxOption, &title[0])
        .hover();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "More actions")
        .click();
    settle(harness);
    harness
        .get_by_label("Chat options")
        .get_by_role_and_label(Role::Button, "Rename")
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

    // Remove after 30 days, from a right-click, says so over the thread.
    harness
        .get_by_role_and_label(chats().0, chats().1)
        .get_by_role_and_label(Role::ListBoxOption, &renamed)
        .click_secondary();
    settle(harness);
    harness
        .get_by_label("Chat options")
        .get_by_role_and_label(Role::Button, "Remove after 30 days")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_label("This chat moves to the trash 30 days after it started.")
            .is_some()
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

/// Neuralwatt connected, with Settings open on the AI plugin's page.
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

/// A workspace with the Tasks and AI plugins on and the provider Local
/// set up, opened on the AI page, with the message sent that makes the
/// model ask to create the task Water the tomatoes, once Noura asks.
fn asking_for_a_tool() -> Option<Tooled> {
    asking_with(serde_json::json!({ "title": "Water the tomatoes" }))
}

/// As [`asking_for_a_tool`], with the model asking to create a task with
/// `arguments`.
fn asking_with(arguments: serde_json::Value) -> Option<Tooled> {
    let mut tooled = calling("tasks__create", arguments, true)?;
    wait_until(&mut tooled.harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
            .is_some()
    });
    Some(tooled)
}

/// A workspace with the Tasks and AI plugins on, the provider Local set
/// up, and Ask before the AI changes your workspace as `ask` says, opened
/// on the AI page, with the message sent that makes the model call the
/// Tasks tool `tool` with `arguments`.
fn calling(tool: &'static str, arguments: serde_json::Value, ask: bool) -> Option<Tooled> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let workspace = parent.path().join("Garden");
    create_workspace(app_data.path(), &workspace);
    plugins::install_shipped(app_data.path(), parent.path(), &[TASKS, AI], true)?;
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
    open_orb(&mut harness, "Noura");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, MESSAGE)
            .is_some()
    });
    send(&mut harness, "Add a task to water the tomatoes");
    Some(Tooled {
        harness,
        provider,
        workspace,
        _folders: (app_data, parent),
    })
}

/// The approval sheet before a call to Tasks' create, as its title names
/// the action.
const TOOL_PROMPT: &str = "Create a task";

/// The sheet before a call to Tasks' list.
const LIST_PROMPT: &str = "List tasks";

/// The approval sheet: its title is the action in the kernel's words,
/// with the Orb and the run under it, then the call's arguments by
/// field, the plugin and the tool, and the scope to allow it for. It
/// opens on Deny, and Escape denies.
#[test]
fn noura_s_tool_prompt_names_the_tool_its_plugin_and_input_and_escape_denies() {
    let Some(mut tooled) = asking_for_a_tool() else {
        return;
    };
    let harness = &mut tooled.harness;
    let dialog = harness.get_by_role_and_label(Role::AlertDialog, TOOL_PROMPT);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    // The tool's description, written for the model, stays out of it.
    let shown = texts(dialog.query_all(By::new().role(Role::Label)));
    assert_eq!(
        shown,
        [
            TOOL_PROMPT,
            "Noura · Add a task to water the tomatoes",
            "title",
            "Water the tomatoes",
            "Tasks · create",
        ],
    );
    let scopes = dialog.get_by_role_and_label(Role::RadioGroup, "Allow for");
    let options: Vec<String> = scopes
        .query_all(By::new().role(Role::RadioButton))
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    // A plain chat has no Orb file, so Always doesn't show.
    assert_eq!(options, ["Once", "This run", "1 hour"]);
    assert_eq!(
        scopes
            .get_by_role_and_label(Role::RadioButton, "Once")
            .accesskit_node()
            .toggled(),
        Some(egui::accesskit::Toggled::True)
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
    let row = harness.get_by_role_and_label(Role::Button, "Create a task");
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
            .get_by_role_and_label(Role::Button, "Create a task")
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    assert!(
        !tooled
            .workspace
            .join("Tasks/Water the tomatoes.md")
            .exists()
    );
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

/// The timed scope reads 1 hour, and once picked its menu offers Today,
/// which allows the call until midnight as a signed record.
#[test]
fn the_timed_scope_offers_today_from_its_menu() {
    let Some(mut tooled) = asking_for_a_tool() else {
        return;
    };
    let harness = &mut tooled.harness;
    let radio = |harness: &Ui, label: &str| {
        harness
            .get_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
            .get_by_role_and_label(Role::RadioGroup, "Allow for")
            .get_by_role_and_label(Role::RadioButton, label)
            .accesskit_node()
            .toggled()
    };
    harness
        .get_by_role_and_label(Role::RadioButton, "1 hour")
        .click();
    settle(harness);
    assert_eq!(
        radio(harness, "1 hour"),
        Some(egui::accesskit::Toggled::True)
    );
    harness
        .get_by_role_and_label(Role::RadioButton, "1 hour")
        .click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItem, "Today")
        .click();
    settle(harness);
    assert_eq!(
        radio(harness, "Today"),
        Some(egui::accesskit::Toggled::True)
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
    harness
        .get_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
        .get_by_role_and_label(Role::Button, "Allow")
        .click();
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, TOOL_PROMPT)
            .is_none()
            && all_labels(harness).contains(&"Done.".to_owned())
    });
    assert!(
        tooled
            .workspace
            .join("Tasks/Water the tomatoes.md")
            .exists()
    );
    let records = approval_records(&tooled.workspace);
    assert_eq!(records.len(), 1, "{records:?}");
    assert!(records[0].contains("\nscope: until "), "{}", records[0]);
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
    assert!(
        !tooled
            .workspace
            .join("Tasks/Water the tomatoes.md")
            .exists()
    );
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
    let Some(mut tooled) = calling("tasks__list", serde_json::json!({}), true) else {
        return;
    };
    assert!(tooled.harness.state().app().ai_asks_before_changes());
    ran_without_a_prompt(&mut tooled.harness, "Listed tasks");
    assert_eq!(tooled.provider.requests.load(Ordering::SeqCst), 2);
}

#[test]
fn with_asking_off_a_write_tool_runs_without_a_prompt_and_shows_what_it_did() {
    let arguments = serde_json::json!({ "title": "Water the tomatoes" });
    let Some(mut tooled) = calling("tasks__create", arguments, false) else {
        return;
    };
    ran_without_a_prompt(&mut tooled.harness, "Created a task");
    assert!(
        tooled
            .workspace
            .join("Tasks/Water the tomatoes.md")
            .exists()
    );
}

#[test]
fn undo_run_shows_under_a_run_that_changed_files_and_reverses_it() {
    let arguments = serde_json::json!({ "title": "Water the tomatoes" });
    let Some(mut tooled) = calling("tasks__create", arguments, false) else {
        return;
    };
    ran_without_a_prompt(&mut tooled.harness, "Created a task");
    let task = tooled.workspace.join("Tasks/Water the tomatoes.md");
    assert!(task.exists());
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
    assert!(!task.exists());
}

#[test]
fn an_undo_names_the_files_that_changed_after_the_run() {
    let arguments = serde_json::json!({ "title": "Water the tomatoes" });
    let Some(mut tooled) = calling("tasks__create", arguments, false) else {
        return;
    };
    ran_without_a_prompt(&mut tooled.harness, "Created a task");
    let harness = &mut tooled.harness;
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Undo run")
            .is_some()
    });
    // You change the task in another app after the run.
    let task = tooled.workspace.join("Tasks/Water the tomatoes.md");
    let mut text = std::fs::read_to_string(&task).unwrap();
    text.push_str("Twice a week.\n");
    std::fs::write(&task, &text).unwrap();

    let harness = &mut tooled.harness;
    harness
        .get_by_role_and_label(Role::Button, "Undo run")
        .click();
    settle(harness);
    wait_until(harness, |harness| {
        all_labels(harness)
            .contains(&"Kept Tasks/Water the tomatoes.md: it changed after the run.".to_owned())
    });
    assert!(all_labels(harness).contains(&"Undone".to_owned()));
    assert_eq!(std::fs::read_to_string(&task).unwrap(), text);
}

/// A provider that asks to list the tasks in answer to each message, and
/// says Done. once it has the list.
#[derive(Default)]
struct ListsEachTime {
    requests: AtomicUsize,
}

impl AiStreamer for ListsEachTime {
    fn stream(
        &self,
        _request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let index = self.requests.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move {
            let events = if index.is_multiple_of(2) {
                vec![Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: vec![AiToolCall {
                        call_id: format!("call_{index}"),
                        name: "tasks__list".into(),
                        arguments: serde_json::json!({}),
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

/// Click the button `label` in Settings, scrolling to it first.
fn click_in_settings(harness: &mut Ui, label: &str) {
    harness
        .get_by_role_and_label(Role::Dialog, "Settings")
        .get_by_role_and_label(Role::Button, label)
        .scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(Role::Dialog, "Settings")
        .get_by_role_and_label(Role::Button, label)
        .click();
    settle(harness);
}

#[test]
fn a_read_only_tool_a_new_build_claims_asks_until_you_allow_the_build() {
    let Some(component) = plugins::built(TASKS.library) else {
        return;
    };
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    // Tasks as an earlier build that claimed no tool only reads.
    let claimed = "read-only = [\"list\"]\n";
    assert!(TASKS.manifest.contains(claimed));
    let earlier = TASKS.manifest.replace(claimed, "");
    let entry = format!("{}.wasm", TASKS.library);
    let tasks = plugins::folder(parent.path(), &earlier, &entry, &component);
    plugins::install_and_enable(app_data.path(), &tasks, "tasks");
    let ai = tempfile::tempdir().unwrap();
    if plugins::install_shipped(app_data.path(), ai.path(), &[AI], true).is_none() {
        return;
    }
    set_up_provider(app_data.path());
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    let provider = Arc::new(ListsEachTime::default());
    let app = harness.state_mut().app_mut();
    app.set_ai_client(provider.clone());
    // A read the build claims but you never approved counts as a change,
    // which asks while the chat asks before changes.
    app.set_ai_asks_before_changes(true).unwrap();
    settle(&mut harness);
    open_orb(&mut harness, "Noura");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Form, MESSAGE)
            .is_some()
    });

    send(&mut harness, "What's on my list?");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::AlertDialog, LIST_PROMPT)
            .is_some()
    });
    let shown = texts(
        harness
            .get_by_role_and_label(Role::AlertDialog, LIST_PROMPT)
            .query_all(By::new().role(Role::Label)),
    );
    assert_eq!(
        shown.last().map(String::as_str),
        Some("Tasks · list"),
        "{shown:?}"
    );
    harness
        .get_by_role_and_label(Role::AlertDialog, LIST_PROMPT)
        .get_by_role_and_label(Role::Button, "Allow")
        .click();
    wait_until(&mut harness, |harness| {
        all_labels(harness).contains(&"Done.".to_owned())
    });

    // The new build claims list only reads. Its review names the tool,
    // and nothing changes until you allow it.
    std::fs::write(tasks.join("plugin.toml"), TASKS.manifest).unwrap();
    wait_until(&mut harness, |harness| {
        harness
            .state()
            .app()
            .plugins()
            .iter()
            .any(|row| row.id == "tasks" && !row.update.is_empty())
    });
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Dialog, "Settings")
        .get_by_role_and_label(Role::Button, "Plugins")
        .click();
    harness.run();
    click_in_settings(&mut harness, "Tasks settings");
    let pending = texts(
        harness
            .get_by_role_and_label(Role::Dialog, "Settings")
            .get_by_role_and_label(Role::Group, "Pending update")
            .query_all(By::new().role(Role::Label)),
    );
    assert!(
        pending.contains(&"Run without asking: list.".to_owned()),
        "{pending:?}"
    );
    click_in_settings(&mut harness, "Allow and run");
    wait_until(&mut harness, |harness| {
        harness
            .state()
            .app()
            .plugin_tools()
            .iter()
            .any(|tool| tool.plugin_id == "tasks" && tool.name == "list" && tool.read_only)
    });
    press(&mut harness, Key::Escape);
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_none()
    });

    send(&mut harness, "And now?");
    wait_until(&mut harness, |harness| {
        assert!(
            harness
                .query_by_role_and_label(Role::AlertDialog, LIST_PROMPT)
                .is_none(),
            "Noura asks about nothing"
        );
        provider.requests.load(Ordering::SeqCst) == 4
            && all_labels(harness)
                .iter()
                .filter(|label| *label == "Done.")
                .count()
                == 2
    });
}

/// The AI plugin's page in Settings has the switch, off until you turn it
/// on, as plain chats start in Auto mode, and the choice reaches the app.
#[test]
fn the_ai_plugin_s_page_has_the_asking_switch_off_by_default() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    if plugins::install_shipped(app_data.path(), parent.path(), &[AI], true).is_none() {
        return;
    }
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    harness
        .state_mut()
        .app_mut()
        .open_settings_at("ai-providers");
    settle(&mut harness);
    let toggled = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Switch, ASK_BEFORE_CHANGES)
            .accesskit_node()
            .toggled()
    };
    assert_eq!(toggled(&harness), Some(egui::accesskit::Toggled::False));
    harness
        .get_by_role_and_label(Role::Switch, ASK_BEFORE_CHANGES)
        .click_accesskit();
    settle(&mut harness);
    assert_eq!(toggled(&harness), Some(egui::accesskit::Toggled::True));
    assert!(harness.state().app().ai_asks_before_changes());
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

const ASK_BEFORE_CHANGES: &str = "Ask before the AI changes your workspace";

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
    assert!(
        tooled
            .workspace
            .join("Tasks/Water the tomatoes.md")
            .exists()
    );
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
        let offers = ["noura__search_notes", "noura__list_notes", "noura__read"]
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
                "noura__search_notes",
                serde_json::json!({ "query": "Thursday review" }),
            ))],
            Some(found) if found.get("results").is_some() => vec![Ok(call(
                "noura__read",
                serde_json::json!({ "path": found["results"][0]["path"] }),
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
    if plugins::install_shipped(app_data.path(), parent.path(), &[AI], true).is_none() {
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
    open_orb(&mut harness, "Noura");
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
    assert_eq!(provider.requests.load(Ordering::SeqCst), 3);
    assert!(provider.offered.load(Ordering::SeqCst));
    // Each call shows as a quiet row that says it ran.
    for title in ["Searched notes", "Read a note"] {
        let row = harness.get_by_role_and_label(Role::Button, title);
        assert_eq!(
            row.accesskit_node().description().as_deref(),
            Some("Done"),
            "{title}"
        );
    }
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
        "title": "Water the tomatoes",
        "body": body,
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

#[test]
fn without_a_provider_the_page_offers_open_ai_settings_which_opens_settings_on_ai() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    if plugins::install_shipped(app_data.path(), parent.path(), &[AI], true).is_none() {
        return;
    }
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system);
    settle(&mut harness);
    open_orb(&mut harness, "Noura");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Open AI settings")
            .is_some()
    });
    harness.get_by_label("Connect an AI provider");

    harness
        .get_by_role_and_label(Role::Button, "Open AI settings")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Dialog, "Settings")
            .is_some()
    });
    // The AI settings live on the AI plugin's page in Plugins.
    let settings = harness.state().app().settings().unwrap().clone();
    assert_eq!(settings.section, app_core::settings_section::PLUGINS);
    assert_eq!(settings.plugin_details.as_deref(), Some("ai"));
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
    if plugins::install_shipped(app_data.path(), parent.path(), &[AI], true).is_none() {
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
    click_in(&mut harness, openai, Role::Button, "Continue with ChatGPT");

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

    let notice = "You're using your ChatGPT plan";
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
            .query_by_role_and_label(Role::Button, "Continue with ChatGPT")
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
    // Web search is for the AI plugin's chats, so its switch stays there.
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Web search")
            .is_none()
    );

    // Search settings finds the AI settings, and choosing them opens the
    // same page in Plugins.
    harness.state_mut().app_mut().show_plugin_details(None);
    harness.state_mut().app_mut().set_settings_query("api keys");
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_by_role_and_label(Role::Button, "AI")
        .click_accesskit();
    settle(&mut harness);
    let settings = harness.state().app().settings().unwrap();
    assert_eq!(settings.section, app_core::settings_section::PLUGINS);
    assert_eq!(settings.plugin_details.as_deref(), Some("transcription"));
    harness.get_by_role_and_label(Role::Group, "OpenAI");
    assert!(
        harness
            .query_by_role_and_label(Role::Group, "Web search")
            .is_none()
    );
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
    if plugins::install_shipped(app_data.path(), parent.path(), &[AI], true).is_none() {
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
    open_orb(&mut harness, "Noura");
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
/// requests, then says Done.
#[derive(Default)]
struct ListsOnAndOn {
    requests: AtomicUsize,
}

impl AiStreamer for ListsOnAndOn {
    fn stream(
        &self,
        _request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let index = self.requests.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move {
            let events = if index < 52 {
                vec![Ok(AiProviderStreamEvent::Completed {
                    usage: None,
                    stop_reason: None,
                    tool_calls: vec![AiToolCall {
                        call_id: format!("call_{index}"),
                        name: "noura__list_notes".into(),
                        arguments: serde_json::json!({}),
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
        all_labels(harness).contains(&"Took 50 steps".to_owned()),
        "{:?}",
        all_labels(harness)
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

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
