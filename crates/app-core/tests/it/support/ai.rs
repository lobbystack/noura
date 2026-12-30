//! The AI plugin in a running app with a fake provider: a provider client
//! that records each request and streams what the test tells it to, and
//! helpers that set up providers and read and drive the AI page.

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use app_core::{
    ActivityState, AiProviderInput, App, Field, InputValue, PluginEvent, PluginPlace, Submission,
    Target, ViewKind, ViewNode,
};
use local_core::{
    AiContentPart, AiProviderEventStream, AiProviderStreamEvent, AiStopReason, AiStreamer,
    AiToolCall, AiTransportMessage, CoreError, ErrorCategory, ResolvedAiStreamRequest,
};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use super::plugins::{self, PluginFolder};

/// The Chat plugin's page (used by plain-chat tests in this module).
pub const PAGE: &str = "plugin:chat:chat";

/// The Orbs plugin's page.
pub const ORBS_PAGE: &str = "plugin:orbs:orbs";

/// Noura's core tools offered by default on desktop (`read`, `write`, `edit`,
/// `ask`), plus `list` and `search` on mobile where there is no `bash`.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub const NOTE_TOOLS: [&str; 4] = ["read", "write", "edit", "ask"];

#[cfg(any(target_os = "ios", target_os = "android"))]
pub const NOTE_TOOLS: [&str; 6] = ["read", "search", "list", "write", "edit", "ask"];

/// Noura's web tools, which a plain chat offers while web search is on.
pub const WEB_TOOLS: [&str; 2] = ["web_search", "web_fetch"];

/// Noura's command tools, which a plain chat offers on desktop.
pub const COMMAND_TOOLS: [&str; 2] = ["bash", "bash_poll"];

/// Noura's core tools, `propose_change`, and command tools, as a plain chat
/// offers them while web search is off.
pub fn chat_tools_offline() -> Vec<String> {
    NOTE_TOOLS
        .iter()
        .chain(["propose_change", "install_plugin"].iter())
        .chain(COMMAND_TOOLS.iter())
        .map(|tool| (*tool).to_owned())
        .collect()
}

/// Noura's core tools, `propose_change`, the web tools, and the command tools,
/// as a plain chat offers them while web search is on. Plugin tools are not injected.
pub fn chat_tools(_plugin_tools: &[&str]) -> Vec<String> {
    NOTE_TOOLS
        .iter()
        .chain(["propose_change", "install_plugin"].iter())
        .chain(WEB_TOOLS.iter())
        .chain(COMMAND_TOOLS.iter())
        .map(|tool| (*tool).to_owned())
        .collect()
}

/// The Chat plugin's manifest, as its crate ships it.
pub const MANIFEST: &str = include_str!("../../../../plugins/chat/plugin.toml");

/// The Orbs plugin's manifest, as its crate ships it.
pub const ORBS_MANIFEST: &str = include_str!("../../../../plugins/orbs/plugin.toml");

/// What the fake provider's failure carries: a provider's own answer, a
/// header and a key, none of which may reach a plugin or a file.
pub const RAW_FAILURE: &str = "HTTP 401 {\"error\":\"bad key\"} authorization: Bearer sk-raw-key";

/// What a request carried to the fake provider.
#[derive(Debug, Clone)]
pub struct Request {
    pub provider: String,
    pub kind: String,
    pub model: String,
    pub endpoint: Option<String>,
    pub key: Option<String>,
    /// The text of each system message, Noura's instructions first.
    pub system: Vec<String>,
    /// Each other message as `role: text`, tool calls and results as JSON.
    pub messages: Vec<String>,
    pub tools: Vec<String>,
    /// How hard the request asked the model to reason.
    pub reasoning: Option<local_core::AiReasoning>,
    /// The message the prompt cache may end after.
    pub cache_after: Option<usize>,
}

/// What the fake provider sends next on one request's stream.
enum Say {
    Text(String),
    /// What the model thinks, in words to read.
    Aloud(String),
    Done(Vec<AiToolCall>),
    Fail,
    /// A failure with this code, as the provider client classifies one.
    FailWith(&'static str),
    /// The reasoning the answer's tool calls need sent back.
    Thoughts(Vec<AiContentPart>),
}

/// One request's stream, open until the test ends it or Noura drops it.
struct Open {
    sender: UnboundedSender<Say>,
    /// Set when Noura dropped the stream before it ended.
    dropped: Arc<Mutex<bool>>,
}

/// A provider client that answers each request as the test says. It
/// streams nothing until the test calls [`FakeProvider::say`].
#[derive(Default)]
pub struct FakeProvider {
    requests: Mutex<Vec<Request>>,
    open: Mutex<Vec<Open>>,
    /// What it says about a key, once the test lets it.
    pub key_check: Mutex<Option<local_core::AiKeyCheck>>,
    /// The context window its server reports, and how often Noura asked.
    pub window: Mutex<(Option<u32>, usize)>,
    /// The models `list_models` returns, when a test configures them.
    pub listed_models: Mutex<Option<local_core::Result<Vec<String>>>>,
}

/// Records that Noura dropped a stream it hadn't finished, as when a
/// request is cancelled.
struct DropGuard {
    dropped: Arc<Mutex<bool>>,
    ended: bool,
}

impl Drop for DropGuard {
    fn drop(&mut self) {
        if !self.ended {
            *self.dropped.lock().unwrap() = true;
        }
    }
}

impl FakeProvider {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Every request so far, oldest first.
    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    /// Stream `text` on request `index`.
    pub fn say(&self, index: usize, text: &str) {
        self.send(index, Say::Text(text.to_owned()));
    }

    /// Stream `text` on request `index` as what the model thinks.
    pub fn think_aloud(&self, index: usize, text: &str) {
        self.send(index, Say::Aloud(text.to_owned()));
    }

    /// End request `index`'s answer.
    pub fn finish(&self, index: usize) {
        self.send(index, Say::Done(Vec::new()));
    }

    /// Send the reasoning of request `index`'s answer, which its tool
    /// calls need sent back.
    pub fn think(&self, index: usize, parts: Vec<AiContentPart>) {
        self.send(index, Say::Thoughts(parts));
    }

    /// End request `index`'s answer with calls to these tools.
    pub fn call_tools(&self, index: usize, calls: Vec<AiToolCall>) {
        self.send(index, Say::Done(calls));
    }

    /// Fail request `index` as a provider that answered with an error.
    pub fn fail(&self, index: usize) {
        self.send(index, Say::Fail);
    }

    /// End request `index`'s stream with a failure the provider client
    /// classified as `code`.
    pub fn fail_with(&self, index: usize, code: &'static str) {
        self.send(index, Say::FailWith(code));
    }

    /// Whether Noura dropped request `index`'s stream before it ended.
    pub fn cancelled(&self, index: usize) -> bool {
        *self.open.lock().unwrap()[index].dropped.lock().unwrap()
    }

    fn send(&self, index: usize, say: Say) {
        let open = self.open.lock().unwrap();
        open[index]
            .sender
            .send(say)
            .expect("the request's stream is open");
    }
}

impl AiStreamer for FakeProvider {
    fn context_window<'a>(
        &'a self,
        _provider: &'a local_core::AiProviderConfig,
    ) -> Pin<Box<dyn Future<Output = Option<u32>> + Send + 'a>> {
        let mut window = self.window.lock().unwrap();
        window.1 += 1;
        let reported = window.0;
        Box::pin(async move { reported })
    }

    fn list_models<'a>(
        &'a self,
        _provider: &'a local_core::AiProviderConfig,
        _key: Option<&'a str>,
    ) -> Pin<Box<dyn Future<Output = local_core::Result<Vec<String>>> + Send + 'a>> {
        let result = match self.listed_models.lock().unwrap().clone() {
            Some(result) => result,
            None => Ok(Vec::new()),
        };
        Box::pin(async move { result })
    }

    fn check_key<'a>(
        &'a self,
        _provider: &'a local_core::AiProviderConfig,
        _key: &'a str,
    ) -> Pin<Box<dyn Future<Output = local_core::AiKeyCheck> + Send + 'a>> {
        Box::pin(async {
            loop {
                if let Some(said) = *self.key_check.lock().unwrap() {
                    return said;
                }
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        })
    }

    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = local_core::Result<AiProviderEventStream>> + Send + '_>> {
        let recorded = Request {
            provider: request.provider.id.clone(),
            kind: request.provider.kind.clone(),
            model: request.provider.model.clone(),
            endpoint: request.provider.endpoint.clone(),
            key: request.credential.clone(),
            system: request
                .messages
                .iter()
                .filter(|message| message.role == "system")
                .map(|message| {
                    message
                        .content
                        .iter()
                        .map(|part| match part {
                            AiContentPart::Text { text } => text.clone(),
                            other => format!("{other:?}"),
                        })
                        .collect()
                })
                .collect(),
            messages: request
                .messages
                .iter()
                .filter(|message| message.role != "system")
                .map(message_line)
                .collect(),
            tools: request.tools.iter().map(|tool| tool.name.clone()).collect(),
            reasoning: request.reasoning,
            cache_after: request.cache_after,
        };
        let (sender, receiver) = unbounded_channel();
        let dropped = Arc::new(Mutex::new(false));
        self.open.lock().unwrap().push(Open {
            sender,
            dropped: dropped.clone(),
        });
        self.requests.lock().unwrap().push(recorded);
        let guard = DropGuard {
            dropped,
            ended: false,
        };
        Box::pin(async move {
            let stream = futures::stream::unfold(
                (receiver, guard),
                |(mut receiver, mut guard)| async move {
                    let event = match receiver.recv().await? {
                        Say::Text(text) => Ok(AiProviderStreamEvent::TextDelta(text)),
                        Say::Aloud(text) => Ok(AiProviderStreamEvent::ThoughtDelta(text)),
                        Say::Done(tool_calls) => {
                            guard.ended = true;
                            Ok(AiProviderStreamEvent::Completed {
                                usage: None,
                                stop_reason: Some(AiStopReason::Completed { raw: "stop".into() }),
                                tool_calls,
                            })
                        }
                        Say::Fail => {
                            guard.ended = true;
                            // A careless client could pass along what the
                            // provider answered, its headers and the key.
                            let mut error = CoreError::new(
                                "provider_request_failed",
                                ErrorCategory::Provider,
                                RAW_FAILURE,
                                "ai_stream",
                            );
                            error.details = Some(serde_json::json!({ "body": RAW_FAILURE }));
                            Err(error)
                        }
                        Say::Thoughts(parts) => Ok(AiProviderStreamEvent::Thoughts(parts)),
                        Say::FailWith(code) => {
                            guard.ended = true;
                            Err(CoreError::new(
                                code,
                                ErrorCategory::Provider,
                                "The AI provider request failed",
                                "ai_stream",
                            ))
                        }
                    };
                    Some((event, (receiver, guard)))
                },
            );
            let stream: AiProviderEventStream = Box::pin(stream);
            Ok(stream)
        })
    }
}

/// `message` as `role: text`, tool calls and results as JSON.
///
/// The line that says when you sent a message, which holds the real time,
/// is left out; `message_times` checks it.
pub fn message_line(message: &AiTransportMessage) -> String {
    let parts: Vec<String> = message
        .content
        .iter()
        .map(|part| match part {
            AiContentPart::Text { text } => match text.strip_prefix("[Sent ") {
                Some(rest) if message.role == "user" => rest
                    .split_once("]\n")
                    .map_or("", |(_, said)| said)
                    .to_owned(),
                _ => text.clone(),
            },
            AiContentPart::ToolCall {
                call_id,
                name,
                arguments,
            } => format!("call {call_id} {name} {arguments}"),
            AiContentPart::ToolResult {
                call_id, content, ..
            } => format!("result {call_id} {content}"),
            AiContentPart::Thought {
                kind, signature, ..
            } => format!(
                "thought {kind} {}",
                signature.as_deref().unwrap_or_default()
            ),
            AiContentPart::Image { media_type, data } => {
                format!("image {media_type} {} bytes", data.len())
            }
        })
        .collect();
    format!("{}: {}", message.role, parts.join(" | "))
}

/// A provider for `kind` and `model`, turned on, with `key` when given.
pub fn provider(name: &str, kind: &str, model: &str, key: Option<&str>) -> AiProviderInput {
    AiProviderInput {
        id: None,
        name: name.to_owned(),
        kind: kind.to_owned(),
        model: model.to_owned(),
        endpoint: None,
        enabled: true,
        key: key.map(str::to_owned),
        context_window: None,
        shown_models: None,
        hidden_models: None,
    }
}

/// The Chat plugin's folder, or `None` when it isn't built.
pub fn chat_folder() -> Option<PluginFolder> {
    plugins::built("chat_plugin")
        .map(|component| PluginFolder::new(MANIFEST, "chat_plugin.wasm", &component))
}

/// The Orbs plugin's folder, or `None` when it isn't built.
pub fn orbs_folder() -> Option<PluginFolder> {
    plugins::built("orbs_plugin")
        .map(|component| PluginFolder::new(ORBS_MANIFEST, "orbs_plugin.wasm", &component))
}

/// The Chat plugin's folder, or `None` when it isn't built.
pub fn folder() -> Option<PluginFolder> {
    chat_folder()
}

/// Both Chat and Orbs plugins installed and on in `app`'s workspace, talking
/// to `provider`, with the Chat page drawn, or `None` when either isn't built.
pub fn with_ai(app: &mut App, provider: &Arc<FakeProvider>) -> Option<PluginFolder> {
    let chat = chat_folder()?;
    let orbs = orbs_folder()?;
    app.set_ai_client(provider.clone());
    plugins::install_and_enable(app, chat.path(), "chat");
    plugins::install_and_enable(app, orbs.path(), "orbs");
    plugins::wait_until(app, "the Chat and Orbs pages show", |app| {
        app.plugin_frame().page(PAGE).cloned().is_some()
            && app.plugin_frame().page(ORBS_PAGE).cloned().is_some()
    });
    if let Some(Err(problem)) = app.plugin_frame().page(PAGE).cloned() {
        panic!("the Chat page doesn't draw: {problem}");
    }
    if let Some(Err(problem)) = app.plugin_frame().page(ORBS_PAGE).cloned() {
        panic!("the Orbs page doesn't draw: {problem}");
    }
    Some(chat)
}

/// Kept for compatibility with tests that call `leave_home`; Chat opens
/// directly on plain chats now.
pub fn leave_home(_app: &mut App) {}

/// The Chat plugin's sidebar view, if it draws.
fn sidebar(app: &App) -> Option<ViewNode> {
    let view = app.plugin_frame().sidebar(PAGE).cloned()?.ok()?;
    Some(view.root().clone())
}

/// The node with `id` under `node`.
pub fn find<'a>(node: &'a ViewNode, id: &str) -> Option<&'a ViewNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, id))
}

/// The page's view, which must draw.
pub fn page(app: &App) -> app_core::View {
    app.plugin_frame()
        .page(PAGE)
        .cloned()
        .expect("the AI page shows")
        .expect("the AI page draws")
}

/// Every text and Markdown node of the page, top to bottom, Markdown as
/// `md: <text>`, plus any notice shown in the AI sidebar.
pub fn lines(app: &App) -> Vec<String> {
    let view = page(app);
    let mut lines = Vec::new();
    collect(view.root(), &mut lines);
    if let Some(sb) = sidebar(app)
        && let Some(notice) = find(&sb, "chat-notice")
    {
        collect(notice, &mut lines);
    }
    lines
}

fn collect(node: &ViewNode, lines: &mut Vec<String>) {
    match &node.kind {
        // The thread's lines and what the panel reports, without the
        // Orb's name and the panel's own headings and lists.
        ViewKind::SidePanel { .. } => {
            for child in &node.children {
                if let ViewKind::Text(text) = &child.kind {
                    lines.push(text.clone());
                }
            }
            return;
        }
        ViewKind::Pill { .. } => return,
        ViewKind::Text(text) => lines.push(text.clone()),
        ViewKind::Markdown(text) => lines.push(format!("md: {text}")),
        ViewKind::Heading { text, detail, .. } => {
            lines.push(text.clone());
            lines.extend(detail.clone());
        }
        ViewKind::Empty { title, detail, .. } => {
            lines.push(title.clone());
            lines.extend(detail.clone());
        }
        // A message's name for screen readers, such as the model that
        // wrote it, then its text and the lines under it.
        ViewKind::Message {
            label,
            text,
            detail,
            warning,
            ..
        } => {
            lines.push(label.clone());
            lines.push(format!("md: {text}"));
            lines.extend(detail.clone());
            lines.extend(warning.clone());
        }
        // A step's title, then what it shows once open.
        ViewKind::Activity { title, .. } => lines.push(plain(title)),
        _ => {}
    }
    for child in &node.children {
        collect(child, lines);
    }
}

/// The page's buttons' labels.
pub fn buttons(app: &App) -> Vec<String> {
    let view = page(app);
    let mut found = Vec::new();
    buttons_under(view.root(), &mut found);
    found
}

fn buttons_under(node: &ViewNode, found: &mut Vec<String>) {
    match &node.kind {
        // The thread's buttons, without the side panel's.
        ViewKind::SidePanel { .. } => return,
        ViewKind::Button { label } => found.push(label.clone()),
        // The message box's stop button, while an answer comes in.
        ViewKind::Composer {
            stop: Some(label), ..
        } => found.push(label.clone()),
        _ => {}
    }
    for child in &node.children {
        buttons_under(child, found);
    }
}

/// The titles the AI sidebar lists under Chats, top to bottom.
pub fn chat_titles(app: &App) -> Vec<String> {
    let Some(sb) = sidebar(app) else {
        return Vec::new();
    };
    find(&sb, "chats")
        .map(|list| {
            list.children
                .iter()
                .filter(|item| item.id != "new-chat-draft")
                .filter_map(|item| match &item.kind {
                    ViewKind::Item { label, .. } => Some(label.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The chat IDs the AI sidebar lists under Chats, top to bottom.
pub fn chat_ids(app: &App) -> Vec<String> {
    let Some(sb) = sidebar(app) else {
        return Vec::new();
    };
    find(&sb, "chats")
        .map(|list| {
            list.children
                .iter()
                .filter(|item| item.id != "new-chat-draft")
                .map(|item| item.id.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// A step's words with ordinary spaces: an en space parts what it did from
/// what it did it to.
fn plain(title: &str) -> String {
    title.replace('\u{2002}', " ")
}

/// The steps the page shows, such as tool calls, as their titles and
/// states, top to bottom. A line over several steps isn't one itself.
pub fn activities(app: &App) -> Vec<(String, ActivityState)> {
    fn under(node: &ViewNode, found: &mut Vec<(String, ActivityState)>) {
        let is_step = |node: &ViewNode| matches!(node.kind, ViewKind::Activity { .. });
        if let ViewKind::Activity { title, state } = &node.kind
            && !node.children.iter().any(is_step)
        {
            found.push((plain(title), *state));
        }
        for child in &node.children {
            under(child, found);
        }
    }
    let view = page(app);
    let mut found = Vec::new();
    under(view.root(), &mut found);
    found
}

/// The message box, whichever chat or Orb it writes to.
pub fn message_box(node: &ViewNode) -> Option<&ViewNode> {
    let is_box = matches!(node.kind, ViewKind::Composer { .. });
    is_box
        .then_some(node)
        .or_else(|| node.children.iter().find_map(message_box))
}

/// Press the message box's stop button.
pub fn stop(app: &mut App) {
    press(app, "composer");
}

/// Write `text` in the message box and send it to the provider `provider`,
/// which the message box's model control picks first when it asks another.
pub fn send(app: &mut App, text: &str, provider: &str) {
    use_provider(app, provider);
    let view = page(app);
    message_box(view.root()).expect("the message box shows");
    app.send_plugin_event(
        &PluginPlace::Page(PAGE.to_owned()),
        &PluginEvent::Submitted(Submission {
            node: "composer".to_owned(),
            fields: vec![Field {
                node: "composer".to_owned(),
                value: InputValue::Multiline(text.to_owned()),
            }],
        }),
    );
    super::settle(app);
}

/// Have plain chats ask the provider `provider`, with its own model, as a
/// pick from the message box's model control does, unless they ask it now.
pub fn use_provider(app: &mut App, provider: &str) {
    let view = page(app);
    // The control is a grouped picker; a pick sends the same `changed`
    // event a choice input does.
    let Some(ViewKind::GroupedPicker {
        chosen: Some(chosen),
        ..
    }) = find(view.root(), "chat-model").map(|node| node.kind.clone())
    else {
        return;
    };
    let asked: Option<(String, String)> = serde_json::from_str(&chosen).ok();
    if asked.as_ref().is_some_and(|(id, _)| id == provider) {
        return;
    }
    let Some(model) = app
        .ai_models()
        .unwrap()
        .into_iter()
        .find(|model| model.provider == provider)
    else {
        return;
    };
    app.send_plugin_event(
        &PluginPlace::Page(PAGE.to_owned()),
        &PluginEvent::Changed(Field {
            node: "chat-model".to_owned(),
            value: InputValue::Choice(Some(
                serde_json::json!([model.provider, model.id]).to_string(),
            )),
        }),
    );
    super::settle(app);
}

/// Press the button `node` on the page.
pub fn press(app: &mut App, node: &str) {
    app.send_plugin_event(
        &PluginPlace::Page(PAGE.to_owned()),
        &PluginEvent::Pressed(node.to_owned()),
    );
    super::settle(app);
}

/// Open the chat `id` from the sidebar.
pub fn open_chat(app: &mut App, id: &str) {
    app.send_plugin_event(
        &PluginPlace::Page(PAGE.to_owned()),
        &PluginEvent::Activated(Target {
            node: "chats".to_owned(),
            item: id.to_owned(),
        }),
    );
    super::settle(app);
}

/// Start a new chat from the sidebar.
pub fn new_chat(app: &mut App) {
    app.send_plugin_event(
        &PluginPlace::Page(PAGE.to_owned()),
        &PluginEvent::Pressed("new-chat".to_owned()),
    );
    super::settle(app);
}

/// The files under the workspace's `chats` folder, by path, with their
/// text.
pub fn chat_files(root: &std::path::Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    // New chats go in `Chats/`; the fixtures seed older ones in `chats/`.
    // Read the names the disk holds, so a disk that ignores case doesn't
    // list one folder twice.
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.eq_ignore_ascii_case("chats"))
        {
            walk(&entry.path(), root, &mut found);
        }
    }
    found.sort();
    found
}

fn walk(folder: &std::path::Path, root: &std::path::Path, found: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, root, found);
        } else {
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            found.push((relative, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
}

/// Poll until `done` holds, for up to 120 seconds.
pub fn wait_until(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
    let deadline =
        std::time::Instant::now() + app_core::patience(std::time::Duration::from_secs(120));
    loop {
        super::settle(app);
        if done(app) {
            return;
        }
        if std::time::Instant::now() >= deadline {
            let shown = app
                .plugin_frame()
                .page(PAGE)
                .cloned()
                .and_then(Result::ok)
                .map(|_| (lines(app), buttons(app)));
            panic!("timed out waiting until {what}; the page shows {shown:?}");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The tool call Noura asks about, once it asks.
pub fn tool_prompt(app: &mut App) -> app_core::AiToolPrompt {
    wait_until(app, "Noura asks about a tool call", |app| {
        app.ai_tool_prompt().is_some()
    });
    app.ai_tool_prompt().unwrap()
}

/// The chat message files of the workspace, oldest first by name, with
/// their text.
pub fn message_files(root: &std::path::Path) -> Vec<String> {
    chat_files(root)
        .into_iter()
        .filter(|(path, _)| !path.ends_with("/chat.md"))
        .map(|(_, text)| text)
        .collect()
}

/// The value of the frontmatter line `key: value` in `text`.
pub fn frontmatter(text: &str, key: &str) -> Option<String> {
    let (front, _) = text.strip_prefix("---\n")?.split_once("\n---\n")?;
    front
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")))
        .map(|value| value.trim_matches('"').to_owned())
}

/// The body of a chat message file: what follows its frontmatter.
pub fn body(text: &str) -> &str {
    let rest = text.strip_prefix("---\n").unwrap_or(text);
    rest.split_once("\n---\n").map_or(rest, |(_, body)| body)
}

/// The file of the message of `kind`, such as `tool-result`, for the tool
/// call `call`, once Noura wrote it.
pub fn tool_message(app: &mut App, root: &std::path::Path, kind: &str, call: &str) -> String {
    // The first read that finds it keeps it: on Windows a later read can
    // meet the file as it's replaced.
    let found = std::cell::RefCell::new(None);
    wait_until(app, &format!("the {kind} of {call} is written"), |_| {
        let message = message_files(root).into_iter().find(|text| {
            frontmatter(text, "kind").as_deref() == Some(kind)
                && frontmatter(text, "tool_call_id").as_deref() == Some(call)
        });
        let written = message.is_some();
        if written {
            *found.borrow_mut() = message;
        }
        written
    });
    found.into_inner().expect("the message was found")
}

/// The JSON a tool result for the call `call` holds, once Noura wrote it.
pub fn tool_result(app: &mut App, root: &std::path::Path, call: &str) -> serde_json::Value {
    let text = tool_message(app, root, "tool-result", call);
    serde_json::from_str(body(&text).trim()).unwrap_or_else(|_| panic!("not JSON: {text}"))
}

/// The ID of the menu item in the AI sidebar whose ID starts with `prefix`, such as `rename:` and a chat's ID, and whether it's
/// enabled.
pub fn menu_item(app: &App, prefix: &str) -> Option<(String, bool)> {
    find_menu_item(&sidebar(app)?, prefix)
}

fn find_menu_item(node: &ViewNode, prefix: &str) -> Option<(String, bool)> {
    if let ViewKind::MenuItem { enabled, .. } = &node.kind
        && node.id.starts_with(prefix)
    {
        return Some((node.id.clone(), *enabled));
    }
    node.children
        .iter()
        .find_map(|child| find_menu_item(child, prefix))
}

/// Choose the sidebar's menu item whose ID starts with `prefix`.
pub fn choose(app: &mut App, prefix: &str) {
    let (item, enabled) = menu_item(app, prefix).unwrap_or_else(|| panic!("no menu item {prefix}"));
    assert!(enabled, "{prefix} is enabled");
    app.send_plugin_event(
        &PluginPlace::Page(PAGE.to_owned()),
        &PluginEvent::Chosen(item),
    );
    super::settle(app);
}

/// The name field shown to rename a chat, with what it holds.
pub fn name_field(app: &App) -> Option<String> {
    name_node(&sidebar(app)?).map(|(_, value)| value)
}

/// The name field under `node` that renames a chat: its ID and what it holds.
fn name_node(node: &ViewNode) -> Option<(String, String)> {
    match &node.kind {
        ViewKind::NameField { value, .. } if node.id.starts_with("chat-name:") => {
            Some((node.id.clone(), value.clone()))
        }
        _ => node.children.iter().find_map(name_node),
    }
}

/// Name the chat whose item in the sidebar shows the name field `name`, as
/// Enter in the field does.
pub fn name_chat(app: &mut App, name: &str) {
    let (node, started) = name_node(&sidebar(app).unwrap()).unwrap();
    app.send_plugin_text(
        &PluginPlace::Sidebar(PAGE.to_owned()),
        &PluginEvent::Named(app_core::PluginNaming {
            node,
            name: name.to_owned(),
        }),
        Some(&started),
    );
    super::settle(app);
}

/// The detail the AI sidebar shows beside each chat, top to bottom.
pub fn chat_details(app: &App) -> Vec<Option<String>> {
    let Some(sb) = sidebar(app) else {
        return Vec::new();
    };
    find(&sb, "chats")
        .map(|list| {
            list.children
                .iter()
                .filter(|item| item.id != "new-chat-draft")
                .filter_map(|item| match &item.kind {
                    ViewKind::Item { detail, .. } => Some(detail.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The path and text of the only chat's `chat.md` in `root`.
pub fn chat_file(root: &std::path::Path) -> (String, String) {
    chat_files(root)
        .into_iter()
        .find(|(path, _)| path.ends_with("/chat.md"))
        .expect("the chat has its chat.md")
}

/// Send `text` from the page, stream `answer` back, and wait until it
/// shows.
pub fn chat_once(app: &mut App, provider: &FakeProvider, id: &str, text: &str, answer: &str) {
    let sent = provider.requests().len();
    send(app, text, id);
    wait_until(app, "the request leaves", |_| {
        provider.requests().len() == sent + 1
    });
    provider.say(sent, answer);
    provider.finish(sent);
    let shown = format!("md: {answer}");
    wait_until(app, "the answer shows", |app| {
        lines(app).contains(&shown) && buttons(app).is_empty()
    });
}
