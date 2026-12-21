//! Shared setup for the Orbs UI tests: a workspace with the AI plugin on,
//! opened on the Orbs page, and small helpers for reading and driving it.

use std::path::{Path, PathBuf};

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use app_core::{
    App, Platform,
    ai_client::{
        AiContentPart, AiProviderEventStream, AiProviderStreamEvent, AiStreamer,
        ResolvedAiStreamRequest, Result,
    },
};
use egui::Key;
use egui_kittest::kittest::{By, NodeT, Queryable};

use super::{
    FakePicker, FakeSystem, create_workspace, harness_on,
    kit::{Ui, open_page},
    plugins::{self, CHAT, ORBS},
    press, settle, wait_until,
};

/// The box's name while it messages the default Orb.
pub const BOX: &str = "Message Noura";

/// The box's name on the Chat page.
pub const CHAT_BOX: &str = "Ask anything";

/// The default Orb's ID.
pub const DEFAULT_ORB: &str = "orb_00000000000000000000000000";

/// A workspace with the AI plugin on, opened on Orbs.
pub struct Opened {
    pub harness: Ui,
    pub root: PathBuf,
    pub app_data: tempfile::TempDir,
    pub parent: tempfile::TempDir,
}

/// How the workspace starts.
#[derive(Default)]
pub struct Setup {
    /// Set up the provider Local.
    pub provider: bool,
    /// The platform this computer claims.
    pub platform: Option<Platform>,
    /// Files the workspace holds, by path.
    pub files: Vec<(String, String)>,
    /// Let the daily suggestions run start, as a suggestion test wants.
    pub daily_suggestions: bool,
}

/// A workspace with the AI plugin on, opened on Orbs. `None` when the
/// plugin isn't built.
pub fn opened(setup: Setup) -> Option<Opened> {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    let workspace = create_workspace(app_data.path(), &root);
    for (path, text) in &setup.files {
        write_file(&root, path, text);
    }
    plugins::install_shipped(app_data.path(), parent.path(), &[CHAT, ORBS], true)?;
    if setup.provider {
        super::set_up_provider(app_data.path());
        if !setup.daily_suggestions {
            // Today's suggestions already ran, so opening Home doesn't
            // reach for a model.
            let today = jiff::Timestamp::now()
                .to_zoned(jiff::tz::TimeZone::system())
                .date()
                .to_string();
            let seen = app_data.path().join("ai/suggestions.json");
            std::fs::create_dir_all(seen.parent().unwrap()).unwrap();
            std::fs::write(&seen, serde_json::json!({ workspace: today }).to_string()).unwrap();
        }
    }
    let platform = setup.platform.unwrap_or(Platform::current());
    let system = FakeSystem::new(platform);
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |_| {});
    settle(&mut harness);
    open_page(&mut harness, "Orbs");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(egui::accesskit::Role::ListBox, "Orbs")
            .is_some()
            || harness.query_by_label("Create your first Orb").is_some()
    });
    Some(Opened {
        harness,
        root,
        app_data,
        parent,
    })
}

pub fn app(harness: &mut Ui) -> &mut App {
    harness.state_mut().app_mut()
}

/// Write `text` at `path` under `root`, making its folders.
pub fn write_file(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// Type `text` in the box `name`.
pub fn write(harness: &mut Ui, name: &str, text: &str) {
    harness
        .get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, name)
        .focus();
    settle(harness);
    harness
        .get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, name)
        .type_text(text);
    settle(harness);
}

/// Type `text` in the Chat composer and press Return.
pub fn send_in_chat(harness: &mut Ui, text: &str) {
    write(harness, CHAT_BOX, text);
    press(harness, Key::Enter);
}

/// Type `text` in the default Orb's composer and press Return.
pub fn send_to_default_orb(harness: &mut Ui, text: &str) {
    write(harness, BOX, text);
    press(harness, Key::Enter);
}

/// The page's section headings, top to bottom.
pub fn sections(harness: &Ui) -> Vec<String> {
    harness
        .query_all(By::new().role(egui::accesskit::Role::Heading))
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

/// All texts, Markdown and labels on the Orbs page, in order.
pub fn texts(harness: &Ui) -> Vec<String> {
    harness
        .query_all(By::new())
        .filter_map(|node| {
            let node = node.accesskit_node();
            node.label().or_else(|| node.value())
        })
        .collect()
}

/// A run record's file, ended `status` at `finished`, titled `title`.
pub fn record(
    id: &str,
    title: &str,
    status: &str,
    quiet: bool,
    finished: &str,
) -> (String, String) {
    let text = format!(
        "---\nid: {id}\ntype: orb-run\norb_id: {DEFAULT_ORB}\n\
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
pub fn days_ago(days: i64) -> String {
    let then = jiff::Timestamp::now() - jiff::SignedDuration::from_hours(days * 24);
    then.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// This platform's name for this device.
pub fn this_device() -> &'static str {
    match Platform::current() {
        Platform::MacOs => "This Mac",
        Platform::Windows => "This PC",
        Platform::Linux => "This computer",
        Platform::Ios | Platform::Android => "This device",
    }
}

/// A provider that answers each request with the events `answer` returns.
type Answer = dyn Fn(&ResolvedAiStreamRequest) -> Vec<Result<AiProviderStreamEvent>> + Send + Sync;

pub struct Scripted {
    answer: Box<Answer>,
}

pub fn scripted(
    answer: impl Fn(&ResolvedAiStreamRequest) -> Vec<Result<AiProviderStreamEvent>>
    + Send
    + Sync
    + 'static,
) -> Arc<Scripted> {
    Arc::new(Scripted {
        answer: Box::new(answer),
    })
}

impl AiStreamer for Scripted {
    fn stream(
        &self,
        request: ResolvedAiStreamRequest,
    ) -> Pin<Box<dyn Future<Output = Result<AiProviderEventStream>> + Send + '_>> {
        let events = (self.answer)(&request);
        Box::pin(async move {
            let stream: AiProviderEventStream = Box::pin(futures::stream::iter(events));
            Ok(stream)
        })
    }
}

/// How many tool results `request` carries.
pub fn results(request: &ResolvedAiStreamRequest) -> usize {
    request
        .messages
        .iter()
        .flat_map(|message| &message.content)
        .filter(|part| matches!(part, AiContentPart::ToolResult { .. }))
        .count()
}

/// A completed answer that calls `name` with `arguments`.
pub fn call(name: &str, arguments: serde_json::Value) -> Vec<Result<AiProviderStreamEvent>> {
    vec![Ok(AiProviderStreamEvent::Completed {
        usage: None,
        stop_reason: None,
        tool_calls: vec![app_core::ai_client::AiToolCall {
            call_id: format!("call_{name}"),
            name: name.into(),
            arguments,
        }],
    })]
}

/// A completed answer with `text`.
pub fn say(text: &str) -> Vec<Result<AiProviderStreamEvent>> {
    vec![
        Ok(AiProviderStreamEvent::TextDelta(text.to_owned())),
        Ok(AiProviderStreamEvent::Completed {
            usage: None,
            stop_reason: None,
            tool_calls: Vec::new(),
        }),
    ]
}
