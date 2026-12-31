//! The AI service: the providers you set up on this device, their keys in
//! the operating system's credential store, the runs that send a chat to a
//! provider and stream its answer into the chat's files, and one-off
//! completions. Choosing a provider is your say-so, so nothing asks before
//! a request carries workspace content.
//!
//! Plugins that hold the `ai` capability reach it through the host AI
//! interface, and Settings and the tool prompt through [`App`]. Every
//! window shares one service. Provider settings live in this device's app
//! data, never in the workspace, and nothing the service hands a plugin
//! holds a key.
//!
//! Every answer, in a plain chat or an Orb's thread, is a run, and one
//! loop drives them all, in [`run`]: a plain chat's run is the default
//! Orb's. A run writes your message and its record before the request
//! leaves the computer, then the answer streams in on a thread of its
//! own, outside any plugin call, so an answer may take longer than a
//! plugin call's deadline; the plugin draws again as text arrives. Each
//! answer, tool call and result reaches the chat's files, and the run
//! record its step, before the run goes on. Each request starts with
//! Noura's instructions and the workspace's `AGENTS.md`, and a chat that
//! outgrew the provider's context window gets a summary of its earlier
//! messages first.
//!
//! The model may ask to call the tools the run offers: in a plain chat,
//! the tools that plugins on in the workspace register, Noura's note tools
//! in [`notes`] and, while web search works, the web tools in [`web`]; in
//! an Orb's run, the tools its file lists. Noura runs every call itself,
//! never the plugin that sent the message. In a plain chat, a call to a
//! tool that may change the workspace waits for the prompt Noura draws
//! and runs only once you allow that one call, unless you turned off Ask
//! before the AI changes your workspace, in [`asking`]; a call that only
//! reads runs at once. An Orb's run calls its tools without asking. The
//! plugin capability checks apply to every call either way.
//!
//! Orbs, the workspace's personal agents, live in [`orbs`], whose
//! triggers start runs while you're away.
//!
//! [`App`]: crate::App

#![allow(
    clippy::result_large_err,
    reason = "the run steps pass local-core's structured CoreError along, as local-core does"
)]

mod activity;
mod agents_md;
pub mod attachments;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub mod browser;
pub mod browser_pane;
#[cfg_attr(
    any(target_os = "ios", target_os = "android"),
    expect(dead_code, reason = "a phone runs no commands, so no program calls")
)]
mod caller;
mod can_do;
mod catalog;
pub(crate) mod chatgpt;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub mod commands;
mod compact;
mod complete;
pub mod copy;
pub(crate) mod docs;
mod drawn;
mod files;
mod flow;
mod history;
pub(crate) mod home;
mod images;
mod key_check;
mod local_models;
pub(crate) mod location;
pub(crate) mod mcp;
mod mentions;
mod model_list;
pub(crate) mod models;
mod notes;
pub(crate) mod notices;
pub(crate) mod orbs;
mod pending;
mod plugin_builds;
mod plugin_tools;
pub mod prompt;
pub mod proposals;
mod questions;
mod restricted;
pub(crate) mod run;
pub(crate) mod run_view;
mod sent;
pub(crate) mod suggestions;
mod thinking;
pub(crate) use run::blobs::RunBlobSites;
pub use run::blobs::{RunBlobError, RunBlobSite, RunBlobTransport};
pub use run::lease::{LeaseError, LeaseSite, LeaseTransport};
pub(crate) mod skills;
mod tools;
mod unsent;
pub(crate) mod waiting;
mod web;
mod yours;

pub use catalog::{AiCatalogEffort, AiCatalogModel, AiCatalogProvider, ai_provider_catalog};
pub use home::{OrbsHome, RunRow};
pub use key_check::{AiKeyTry, AiKeyTryState};
pub use local_models::{LmStudioModelsState, LmStudioModelsStatus};
#[cfg(feature = "test-hooks")]
pub use location::TestPlace;
pub use location::{
    ExecutorKind, ExecutorPresence, Location as RunLocation, MoveFacts, MoveMenu,
    Place as RunPlace, StuckReason, Unavailable as PlaceUnavailable, executor_presence_rid,
};
pub use model_list::MODEL_LIST_URL;
pub use orbs::OrbTemplate;
pub use plugin_host::{
    AiChangeKind as ChangeKindView, AiFileChange as FileChange, AiPlanItem as PlanItemView,
    AiPlanState as PlanState, AiRunAuthor as RunAuthor, AiRunMessage as RunMessage,
    AiRunStep as RunStep, AiRunView as RunView, AiScheduleRow as ScheduleRow,
    AiSource as RunSource, AiStepState as RunStepState, AiSuggestion as Suggestion,
    AiThreadItem as ThreadItem,
};
pub use run_view::step_detail;
pub use web::WebSearchRow;

/// The size of `text` in tokens, as Noura estimates a request's size
/// before the provider counts it, for tests that hold the prompt to its
/// budget.
#[cfg(feature = "test-hooks")]
pub fn estimate_tokens(text: &str) -> u64 {
    history::estimate(&[history::text("system", text)], None)
}
#[cfg(feature = "test-hooks")]
pub use {
    run::driver::{RunStop as AiRunStop, ToolGate as AiToolGate},
    workspace_format::orb::trigger_run_id,
};

use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, Weak,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use local_core::{
    AiFoundation, AiModelRef, AiProviderConfig, AiStreamEvent, AiStreamFrame, AiStreamInput,
    AiStreamer, AiTransportMessage, AppendChatContextSummaryInput, AppendChatToolResultInput,
    AppendChatUserMessageInput, BeginChatAssistantInput, ChangeChatRetentionInput, Chat,
    ChatMessage, ChatMessageKind, ChatMessageStatus, ChatRead, ChatRetention, CoreError,
    CreateChatInput, FinishChatAssistantInput, FinishChatToolCallInput, GenAiStreamer,
    RenameChatInput, WorkspaceEngine,
};
use plugin_host::{
    AiChat, AiChats, AiFailure, AiMessage, AiMessageKind, AiMessageStatus, AiProvider, AiRequest,
    AiRetention, AiRun, AiRunStatus, AiToolCall, AiToolDefinition, AiToolResult, ServiceError,
};
pub use questions::{AiQuestion, AnsweredChoice};
use tools::PLUGIN_DISABLED;
pub(crate) use tools::ToolBox;
pub use tools::{AiToolDetail, AiToolPrompt};

use crate::{
    AppError, System, Workspace,
    approvals::{self, ApprovalScope},
};

/// Whether this device runs Orbs locally or only controls them on a paired
/// computer or runner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExecutorRole {
    /// Runs Orbs, schedules, triggers, and local shell/browser tools.
    #[default]
    Local,
    /// Client-only device (such as iOS or Android): never runs local Orb
    /// executors or triggers.
    ClientOnly,
}

impl ExecutorRole {
    /// This platform's default execution role.
    pub fn platform_default() -> Self {
        if cfg!(any(target_os = "ios", target_os = "android")) {
            Self::ClientOnly
        } else {
            Self::Local
        }
    }
}

/// The title a chat has until its first message names it.
pub const NEW_CHAT_TITLE: &str = "New chat";

/// The context window Noura counts on for a model it doesn't know, when
/// you didn't set the provider's window, in tokens.
pub const DEFAULT_CONTEXT_WINDOW: u32 = models::FALLBACK_WINDOW;

/// How often a wait for a model's server looks whether you pressed Stop.
const STOP_CHECK: Duration = Duration::from_millis(200);

/// The longest title a chat's first message gives it, in characters.
const TITLE_CHARS: usize = 64;

/// How many days an ephemeral chat lasts, as the workspace format says.
const EPHEMERAL_DAYS: u32 = 30;

/// How often Noura moves expired chats to the trash while a workspace
/// stays open. It also does so each time a workspace opens.
const EXPIRY_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Where the provider settings live, under the app data folder.
const PROVIDERS_FILE: &str = "ai/providers.json";

type Wake = Arc<dyn Fn() + Send + Sync>;
type Executor = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// A provider as Settings lists it. It holds whether the provider has a
/// key, never the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiProviderRow {
    pub id: String,
    pub name: String,
    /// One of [`local_core::AI_PROVIDER_KINDS`], such as `openai`.
    pub kind: String,
    pub model: String,
    /// The address Noura sends requests to, when not the kind's own.
    pub endpoint: Option<String>,
    pub enabled: bool,
    /// Whether its key is in the credential store.
    pub has_key: bool,
    /// How many tokens its model reads at most, when you set it. Without
    /// it, Noura counts on the model's own window when it knows the model,
    /// and on [`DEFAULT_CONTEXT_WINDOW`] otherwise.
    pub context_window: Option<u32>,
    /// The IDs of the models you chose to show.
    /// [`App::ai_provider_models`](crate::App::ai_provider_models) lists
    /// every model with whether the pickers show it.
    pub shown_models: Vec<String>,
    /// The IDs of the models you chose to hide.
    pub hidden_models: Vec<String>,
    /// What's wrong with its key, when something is.
    pub key_state: Option<local_core::AiKeyState>,
}

/// One model a provider offers, as Settings lists it to turn on or off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiProviderModel {
    /// The ID requests name it by, such as `kimi-k3.1-pro`.
    pub id: String,
    /// Its name, such as `Kimi K3.1 Pro`, or its ID when Noura doesn't
    /// know it.
    pub name: String,
    /// Its context window in tokens, when the catalog knows it.
    pub context_window: Option<u32>,
    /// Whether the plugins' model pickers offer it: as you chose, or
    /// as Noura chooses until you do: the newest versions of the models
    /// that call tools and that many providers offer.
    pub enabled: bool,
    /// Whether it is the provider's own model, which stays on so a picker
    /// always has one.
    pub default: bool,
}

/// A provider to add or change in Settings.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AiProviderInput {
    /// The provider to change, or none to add one.
    pub id: Option<String>,
    pub name: String,
    pub kind: String,
    pub model: String,
    pub endpoint: Option<String>,
    pub enabled: bool,
    /// A new key, which goes to the credential store. None keeps the key
    /// the provider has.
    pub key: Option<String>,
    /// How many tokens its model reads at most, or none for the model's
    /// own window, or [`DEFAULT_CONTEXT_WINDOW`] for a model Noura doesn't
    /// know.
    pub context_window: Option<u32>,
    /// The IDs of the models you chose to show, or none to keep the
    /// provider's choices.
    pub shown_models: Option<Vec<String>>,
    /// The IDs of the models you chose to hide, or none to keep the
    /// provider's choices.
    pub hidden_models: Option<Vec<String>>,
}

impl std::fmt::Debug for AiProviderInput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AiProviderInput")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("kind", &self.kind)
            .field("model", &self.model)
            .field("endpoint", &self.endpoint)
            .field("enabled", &self.enabled)
            .field("key", &self.key.as_ref().map(|_| "<hidden>"))
            .field("context_window", &self.context_window)
            .field("shown_models", &self.shown_models)
            .field("hidden_models", &self.hidden_models)
            .finish()
    }
}

/// What a run asks its provider first.
enum Ask {
    /// Write this message, which you typed, to the chat, then answer it.
    Typed(String),
    /// Write this message, which you didn't type, such as a trigger's or a
    /// plugin's, to the chat, then answer it.
    Message(String),
    /// Answer your last message in the chat again, or the messages that
    /// wait there when one `waits`.
    Resume { waits: bool },
    /// Answer the messages that wait in the chat. `typed` when you just
    /// typed the last of them.
    Pending { typed: bool },
}

impl Ask {
    /// Answer `message`, which `plugin` sent.
    fn sent_by(plugin: &str, message: String) -> Self {
        if yours::types_for_you(plugin) {
            Self::Typed(message)
        } else {
            Self::Message(message)
        }
    }
}

/// The registered tool a tool call names.
#[derive(Clone)]
struct Target {
    plugin: String,
    plugin_name: String,
    tool: String,
    /// Its plugin's manifest says it only reads the workspace and you
    /// approved that, or it is one of Noura's tools that change nothing.
    read_only: bool,
    /// What a plugin's tool says it does beyond answering.
    effect: Option<plugin_host::ToolEffect>,
    /// Whether a plugin's tool performs its effect once per idempotency key.
    idempotency: Option<plugin_host::ToolIdempotency>,
    /// The words the plugin's manifest gives its tool, when any.
    words: Option<plugin_host::ToolWord>,
    /// The hosts its plugin's network capability declares.
    network_hosts: Vec<String>,
    /// What a plugin's tool takes.
    schema: String,
}

/// What a run's record holds beyond its start, as the run goes.
#[derive(Clone, Default)]
struct Record {
    tool_calls: u32,
    /// How many answers its chat holds.
    steps: u32,
    /// Where the record was when the run last wrote it.
    path: Option<String>,
    /// Noura began writing how the run ended to its record.
    settling: bool,
    /// Noura wrote how it ended to its record, or tried to.
    settled: bool,
    /// How often the disk refused that write since the run ended.
    refused: u32,
    /// What the run spent, as its machine last counted it.
    spent: run::machine::Spent,
    /// The lease epoch the run is writing under.
    epoch: u64,
    /// The epoch that wrote each step, oldest first.
    step_epochs: Vec<u64>,
    /// The number of its chat's turn that its file names.
    turn: Option<u32>,
}

/// A run: one message of yours and the answers and tool calls it led to,
/// which [`run`]'s step machine drives.
struct Run {
    id: String,
    /// The plugin that sent it, which draws again as the answer arrives.
    plugin: String,
    chat: String,
    provider: String,
    status: AiRunStatus,
    /// The answer streaming in now.
    text: String,
    /// The assistant message the answer goes to.
    message: Option<String>,
    /// The messages of yours this run wrote, which its requests carry even
    /// when the index doesn't list them yet.
    written: Vec<ChatMessage>,
    /// The tool calls of the run's last answer.
    tool_calls: Vec<AiToolCall>,
    /// The tool-call message of each of `tool_calls`, by call ID.
    tool_messages: HashMap<String, String>,
    /// The registered tool each of `tool_calls` names, by call ID, when the
    /// run offers it.
    targets: HashMap<String, Target>,
    failure: Option<AiFailure>,
    /// The stream's operation ID while it streams.
    operation: Option<String>,
    /// Stop was pressed before the stream started, so it stops as soon as
    /// it does.
    stop_requested: bool,
    /// The tools it offers the model.
    tools: Vec<AiToolDefinition>,
    /// The plugins whose tools it offers.
    relies_on: Vec<String>,
    /// The call whose question you see now.
    asking: Option<String>,
    /// The calls whose questions wait behind it, in order. A command that
    /// runs on can ask while the model answers or another call asks.
    asking_next: std::collections::VecDeque<String>,
    /// The calls you allowed, so a second press on Allow changes nothing.
    allowed: HashSet<String>,
    /// Why each of the last answer's calls that ask asks, by call ID.
    asks: HashMap<String, run::gates::Ask>,
    /// The files outside its Orb's `reads` that you let it read.
    outside_reads: HashSet<String>,
    /// The files outside its Orb's `writes` that you let it change.
    outside_writes: HashSet<String>,
    /// A plugin it relied on was turned off.
    interrupted: bool,
    /// It answers your last message again, which it doesn't write.
    resumed: bool,
    /// The Orb it runs for, or none for a plain chat, the default Orb's.
    orb: Option<orbs::OrbJob>,
    /// Its run record, once Noura wrote it.
    record: Option<Record>,
    /// The reasoning each of its answers that asked for tools came with,
    /// by the IDs of those calls, to send back unchanged with their
    /// results. It lives as long as the run in memory: a run resumed after
    /// a quit sends its results without it.
    thoughts: Vec<history::Thoughts>,
    /// Where its driver hears Stop, your answers and a plugin that went.
    events: Option<std::sync::mpsc::Sender<run::machine::Event>>,
    /// What its requests start with, read at its first request.
    prompt: Option<Arc<prompt::Prompt>>,
    /// The images its tool results carry, read once, by call ID and path:
    /// some models give a later turn's call an earlier one's ID.
    images: HashMap<(String, String), Option<images::Picture>>,
    /// The images attached to your messages, by path, read once. None for
    /// one that can't be sent.
    pictures: HashMap<String, Option<images::Picture>>,
    /// The folder a plain chat's run works in, from the note you had
    /// open, or none for the workspace's top.
    folder: Option<String>,
    /// One budget of the run.
    limits: run::machine::Limits,
    /// The budget it reached, while it waits for you to let it continue.
    waiting: Option<run::machine::Limit>,
    /// What the requests since the machine last heard used.
    usage: run::machine::Usage,
    /// What it does now, or did last, in Noura's words, for Orbs Home.
    step: Option<String>,
    /// Where the running call that asked from inside hears your answer,
    /// by the ID its approval names: a command's new host or a change its
    /// write-back held.
    inside_asks: HashMap<String, InsideAsk>,
    /// How many approvals its calls asked from inside, which names the
    /// next one.
    asked_inside: u32,
    /// The milliseconds its calls waited inside for your answers, which
    /// its time budget doesn't count.
    paused_millis: u64,
    /// You pressed Stop: a command it runs ends.
    stopping: bool,
    /// Its lease went to another device, or forked: it sends nothing more
    /// from here.
    let_go: bool,
    /// It ended, and hasn't looked yet for messages that came meanwhile.
    ending: bool,
    /// It ends for good: no run follows it for messages that wait.
    held: bool,
    /// Its message is on disk and waits until the run takes it.
    message_waits: bool,
    /// Another device took over its chat's turn, so it asks nothing more.
    taken_over: bool,
    /// Its message repeats what its Orb is told on every run, as Run now
    /// does, rather than something someone said.
    repeats: bool,
    /// The provider you picked for the last message you added to it, which
    /// the run that follows asks when this one ends first.
    next_provider: Option<String>,
    /// The sign-in or payment it waits for you to finish in its browser.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    browser_wait: Option<browser::WaitState>,
    /// Pre-compaction memory flush already ran for this run.
    memory_flushed: bool,
    /// Currently executing the pre-compaction memory flush (prevents recursion).
    memory_flushing: bool,
    /// The restricted folders whose text it may hold.
    restricted: Vec<local_core::Source>,
    /// The machine state after its latest event, for fencing tests.
    #[cfg(feature = "test-hooks")]
    live_machine: Option<run::machine::RunState>,
}

impl Run {
    fn new(
        id: &str,
        plugin: &str,
        chat: &str,
        provider: &str,
        resumed: bool,
        tools: Vec<AiToolDefinition>,
    ) -> Self {
        Self {
            id: id.to_owned(),
            plugin: plugin.to_owned(),
            chat: chat.to_owned(),
            provider: provider.to_owned(),
            status: AiRunStatus::Streaming,
            text: String::new(),
            message: None,
            written: Vec::new(),
            tool_calls: Vec::new(),
            tool_messages: HashMap::new(),
            targets: HashMap::new(),
            failure: None,
            resumed,
            operation: None,
            stop_requested: false,
            relies_on: tools::plugins_of(&tools),
            tools,
            asking: None,
            asking_next: std::collections::VecDeque::new(),
            allowed: HashSet::new(),
            asks: HashMap::new(),
            outside_reads: HashSet::new(),
            outside_writes: HashSet::new(),
            interrupted: false,
            orb: None,
            record: None,
            thoughts: Vec::new(),
            events: None,
            prompt: None,
            images: HashMap::new(),
            pictures: HashMap::new(),
            folder: None,
            limits: run::machine::Limits::run(false),
            waiting: None,
            usage: run::machine::Usage::default(),
            step: None,
            inside_asks: HashMap::new(),
            asked_inside: 0,
            paused_millis: 0,
            stopping: false,
            let_go: false,
            ending: false,
            held: false,
            message_waits: false,
            taken_over: false,
            repeats: false,
            next_provider: None,
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            browser_wait: None,
            memory_flushed: false,
            memory_flushing: false,
            restricted: Vec::new(),
            #[cfg(feature = "test-hooks")]
            live_machine: None,
        }
    }

    fn public(&self) -> AiRun {
        AiRun {
            id: self.id.clone(),
            chat: self.chat.clone(),
            provider: self.provider.clone(),
            status: self.status,
            text: self.text.clone(),
            message: self.message.clone(),
            message_written: self.resumed || self.message_waits || !self.written.is_empty(),
            tool_calls: self.tool_calls.clone(),
            failure: self.failure.clone(),
        }
    }

    /// Whether the run still works in its chat: it asks the model, runs
    /// tools or waits for you.
    fn live(&self) -> bool {
        matches!(
            self.status,
            AiRunStatus::Streaming | AiRunStatus::WaitingForApproval
        )
    }

    /// Whether it relies on the plugin `plugin`: the plugin sent it, or it
    /// offers the plugin's tools.
    fn relies_on(&self, plugin: &str) -> bool {
        self.plugin == plugin || self.relies_on.iter().any(|known| known == plugin)
    }

    /// Show you the question about `call`, behind the one you see now.
    fn ask(&mut self, call: &str) {
        self.allowed.remove(call);
        if self.asking.is_none() {
            self.asking = Some(call.to_owned());
        } else {
            self.asking_next.push_back(call.to_owned());
        }
        self.status = AiRunStatus::WaitingForApproval;
    }

    /// The question about `call` goes, and the next one shows. Returns
    /// whether it waited.
    fn unask(&mut self, call: &str) -> bool {
        if self.asking.as_deref() == Some(call) {
            self.asking = self.asking_next.pop_front();
        } else {
            let before = self.asking_next.len();
            self.asking_next.retain(|next| next != call);
            if self.asking_next.len() == before {
                return false;
            }
        }
        if self.asking.is_none() && self.status == AiRunStatus::WaitingForApproval {
            self.status = AiRunStatus::Streaming;
        }
        true
    }

    /// Every question goes, and the calls that asked from inside hear that
    /// you didn't allow them.
    fn unask_all(&mut self) {
        self.inside_asks.clear();
        self.asking_next.clear();
        if let Some(call) = self.asking.clone() {
            self.unask(&call);
        }
    }

    /// The calls that wait for your answer: the one whose question you see
    /// first, then those behind it.
    fn waiting_calls(&self) -> impl Iterator<Item = &String> {
        self.asking.iter().chain(&self.asking_next)
    }

    /// Whether the call `call` waits for your answer.
    fn waits_on(&self, call: &str) -> bool {
        self.waiting_calls().any(|waiting| waiting == call)
    }

    /// Why the call `call` asks.
    fn ask_of(&self, call: &str) -> Option<&run::gates::Ask> {
        match self.inside_asks.get(call) {
            Some(inside) => Some(&inside.ask),
            None => self.asks.get(call),
        }
    }

    /// Tell its driver `event`.
    fn tell(&self, event: run::machine::Event) {
        if let Some(events) = &self.events {
            let _ = events.send(event);
        }
    }
}

/// Why a call you allowed doesn't run: nothing waits for it anymore.
fn approval_gone() -> AppError {
    AppError::new("approval_gone", "This run isn't waiting.")
}

/// A running call that asked you from inside.
struct InsideAsk {
    /// Why it asks.
    ask: run::gates::Ask,
    /// The tool it asks about, when that isn't the running call's.
    target: Option<Target>,
    /// Where it hears your answer.
    answer: std::sync::mpsc::Sender<bool>,
    /// The program it asked for, or none when the run's own call asks.
    caller: Option<Arc<caller::Caller>>,
}

#[derive(Default)]
struct State {
    workspace: Option<Arc<Workspace>>,
    runs: HashMap<String, Run>,
    /// The runs that start now, each with its chat: their records may be on
    /// disk before `runs` holds them.
    starting: HashMap<String, String>,
    /// The runs whose tool calls wait for your answers, oldest first.
    approvals: VecDeque<String>,
    /// The chats `create-chat` started whose files aren't written yet:
    /// their first message hasn't gone out.
    new_chats: HashSet<String>,
    /// Whether Stop all Orbs is at work, so nothing an Orb left starts.
    stopping_orbs: bool,
    /// By chat: the prompt tokens the provider counted for its last
    /// request, and that request's size in characters.
    counted: HashMap<String, (u64, usize)>,
    /// The threads of Orb runs a quit left running, which Noura takes up
    /// soon after the workspace opens. Until then their messages stay as
    /// the quit left them.
    recovering: HashSet<String>,
    /// The messages this session wrote that wait for a run, which the index
    /// may not list yet.
    pending: Vec<ChatMessage>,
    /// The questions runs asked that wait for your answer.
    questions: Vec<AiQuestion>,
    /// What models thought before their answers, to show in the chats.
    thinking: thinking::Thinking,
    /// The runs that wait for you to sign in or pay in their browsers,
    /// oldest first.
    browser_waits: Vec<String>,
    /// Staged self-extension proposals waiting for explicit approval.
    proposals: Vec<proposals::SelfExtensionProposal>,
    /// You allowed a call as the program that waited for it went, so it
    /// didn't run, and the app hasn't told you yet.
    allowed_too_late: bool,
}

impl State {
    /// The run `run` waits for your answer.
    fn wait_for_you(&mut self, run: &str) {
        if !self.approvals.iter().any(|waiting| waiting == run) {
            self.approvals.push_back(run.to_owned());
        }
    }

    /// The run `run` waits for your answer no more, once none of its
    /// questions is left.
    fn stop_waiting(&mut self, run: &str) {
        if self.runs.get(run).is_none_or(|run| run.asking.is_none()) {
            self.approvals.retain(|waiting| waiting != run);
        }
    }
}

pub(crate) struct Ai {
    /// The provider settings, or why they can't be read.
    store: Result<AiFoundation, AppError>,
    /// The clock that expires chats.
    system: Arc<dyn System>,
    /// The display language chosen on this device, shared with the session.
    language: Arc<std::sync::RwLock<crate::LanguageChoice>>,
    /// Drives the provider requests.
    runtime: tokio::runtime::Runtime,
    /// The models each provider has.
    model_lists: Arc<model_list::ModelLists>,
    /// Talks to the providers: `genai`, or a fake in tests.
    client: Mutex<Arc<dyn AiStreamer>>,
    /// The tools of the plugins running in the open workspace.
    toolbox: Mutex<Option<Arc<dyn ToolBox>>>,
    state: Mutex<State>,
    /// The plugins to draw again, as text arrived for their runs.
    redraws: Mutex<Vec<String>>,
    wake: Mutex<Option<Wake>>,
    /// Counts the changes windows show: the prompts and providers.
    version: AtomicU64,
    /// The providers changed since the plugins drew, so every plugin that
    /// holds `ai` draws again.
    settings_changed: std::sync::atomic::AtomicBool,
    /// Cached provider rows (including keychain key presence), keyed by
    /// `version`, so settings frames don't hit the keychain on every scroll.
    provider_rows_cache: Mutex<Option<(u64, Vec<AiProviderRow>)>>,
    /// What the footers under finished answers know of their runs and
    /// models, so a chat that redraws doesn't read the run records again.
    answers: Mutex<flow::answer::Known>,
    /// What drawing a chat again needn't read or parse again.
    drawn: Mutex<drawn::Drawn>,
    /// When the open workspace's chats last expired.
    expired: Mutex<Option<Instant>>,
    /// The expiry threads that may still run. Each holds its workspace's
    /// index open, so the service waits for them when it goes.
    expiries: Mutex<Vec<JoinHandle<()>>>,
    /// The web search switch and the web it searches.
    web: web::Web,
    /// What Orbs' triggers keep between checks.
    orb_triggers: Mutex<orbs::triggers::State>,
    /// Wakes the Orbs' runner.
    orb_signal: Arc<orbs::triggers::Signal>,
    /// The runner threads that may still run.
    orb_runner: Mutex<Vec<JoinHandle<()>>>,
    /// By Orb: the thread it was handed whose files aren't written yet,
    /// and the Orb's title.
    orb_threads: Mutex<HashMap<String, (String, String)>>,
    /// Held while the triggers are checked, so two checks don't race.
    orb_checking: Mutex<()>,
    /// What the default Orb asks with, as this device keeps it.
    default_orb: Mutex<orbs::settings::Settings>,
    /// OS keychain credential store used for approved Orb `env` bindings.
    credentials: Arc<dyn local_core::CredentialStore>,
    /// Device-local Code Mode MCP client manager.
    mcp: Arc<mcp::McpManager>,
    /// The server that Settings tests and saves.
    mcp_save: Mutex<mcp::saving::Save>,
    /// Weak self-handle so per-command loopback bridges can call approval/taint hooks.
    weak: std::sync::OnceLock<std::sync::Weak<Self>>,
    /// Materialized read-only bundled docs folder (`$NOURA_DOCS`).
    docs_dir: Option<PathBuf>,
    /// Plugin service for validating, installing, and hot-loading approved plugins.
    plugins: Mutex<Option<crate::plugins::WeakPluginService>>,
    /// Who widened each Orb from this device without signing for it.
    orb_edits: orbs::edits::Edits,
    /// This device's signed grants for Orbs.
    grants: crate::grants::Grants,
    /// The Orb whose grant the approval sheet shows.
    orb_review: Mutex<Option<String>>,
    /// Orbs whose inline permission card was dismissed for this session via
    /// "Don't allow", mapped to the Orb's revision at dismissal time. Cleared
    /// automatically if the Orb's file changes, the user tries to message/run
    /// it, or Noura restarts.
    dismissed_reviews: Mutex<HashMap<String, String>>,
    /// The call you opened on the approval sheet with Details: its run and
    /// its ID.
    approval_sheet: Mutex<Option<(String, String)>>,
    /// A window you work in shows Waiting for you.
    waiting_on_screen: std::sync::Mutex<Vec<waiting::WaitingScope>>,
    /// Chats and Orbs whose latest turn finished while not currently viewed.
    unread_finished: Mutex<notices::UnreadFinished>,
    /// What Orbs' notifications already told you.
    notices: Mutex<notices::Sent>,
    /// What you clicked in Orbs' notifications, oldest first, for the next
    /// pass to open.
    chosen_notices: Arc<Mutex<Vec<notices::NoticeTarget>>>,
    /// Continue with ChatGPT's sign-in under way, and what it left to say.
    chatgpt: Mutex<chatgpt::Flow>,
    /// The key you saved last, while its provider is asked about it.
    key_tries: Mutex<key_check::KeyTries>,
    /// Models discovered from local servers such as LM Studio.
    local_models: Mutex<local_models::LocalModels>,
    /// Says this device's ID in the open workspace's sync, which run
    /// records name as their executor, or none while it doesn't sync.
    executor: Mutex<Option<Executor>>,
    /// Says where the open workspace's runs take their leases, or none
    /// while it doesn't sync (sync-v2.md §34).
    lease_sites: Mutex<Option<run::lease::LeaseSites>>,
    /// The leases of this device's runs.
    leases: Mutex<run::lease::Leases>,
    /// Says where the open workspace's run blobs and browser state go, or
    /// none while it doesn't sync.
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    run_blob_sites: Mutex<Option<RunBlobSites>>,
    /// The base archive schedule and index of this device's runs.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    run_archives: Mutex<HashMap<String, run::blobs::RunArchiveState>>,
    /// How long each rank among an Orb's executors waits before it takes
    /// a trigger's run.
    rank_wait: Mutex<std::time::Duration>,
    /// Whose turn it is in the chats of a workspace that syncs.
    turns: Mutex<run::turns::Turns>,
    /// Whether you paused the open workspace's sync.
    sync_paused: Mutex<Option<run::turns::SyncPaused>>,
    /// This device's app data folder, which holds the global `AGENTS.md`.
    app_data: PathBuf,
    /// The runs you started and the messages you typed on this device.
    yours: yours::Yours,
    /// The note open in the window that last sent a plugin an event, whose
    /// folder a plain chat's run works in.
    focus: Mutex<Option<String>>,
    /// How many Orbs waited for review when the Orbs were last listed.
    waiting_review: AtomicU32,
    /// How many runs had reached a limit when Home last looked.
    waiting_runs: AtomicU32,
    /// Asks for permission to notify you when you start a run.
    notifier: Mutex<Option<Arc<dyn crate::Notifier>>>,
    /// The commands runs start, with this computer's sandbox.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    commands: commands::Commands,
    /// Set as Noura quits. A command starts while its thread reads this, so
    /// the quit knows every command there is.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    quitting: std::sync::RwLock<bool>,
    /// Orbs' browsers, and each run's.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    browsers: browser::Browsers,
    /// A test's browser pane controller, in place of each run's browser.
    pane_controller: Mutex<Option<Arc<dyn browser_pane::PaneController>>>,
    /// Each run's pane session.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pane_sessions: Mutex<HashMap<String, Arc<dyn browser_pane::PaneSession>>>,
    /// Browser waits a test added, in place of a browser tool's sensitive
    /// field.
    #[cfg(all(
        feature = "test-hooks",
        not(any(target_os = "ios", target_os = "android"))
    ))]
    test_browser_waits: Mutex<Vec<browser::AiBrowserWait>>,
    /// What tests hook into the runs.
    #[cfg(feature = "test-hooks")]
    hooks: Mutex<run::driver::RunHooks>,
    /// Where Home's composer starts its next run, by stable place ID.
    composer_place: Mutex<String>,
    /// The files attached to messages you haven't sent.
    drafts: Mutex<attachments::Drafts>,
    /// The words you wrote in message boxes and haven't sent.
    unsent: unsent::Unsent,
    /// By chat: the lock of whoever writes to it.
    chat_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    /// Online desktop and runner executors heard via realtime presence.
    executor_presence: Mutex<Vec<location::ExecutorPresence>>,
    /// Places other than this device and Noura Cloud: devices and runners
    /// from sync, or a test's.
    extra_places: Mutex<Vec<location::PlaceEntry>>,
    /// Whether Noura offers to run Orbs away from your computers.
    runs_on_servers: std::sync::atomic::AtomicBool,
    /// What each run would leave behind if it moved.
    move_facts: Mutex<HashMap<String, location::MoveFacts>>,
    /// Moves a menu holds for Move to confirm, by run.
    pending_moves: Mutex<location::PendingMoves>,
    /// Moves under way, by run, to their destination.
    moving: Mutex<HashMap<String, location::Location>>,
    /// Whether drawing Orbs Home may start the daily suggestions run, off
    /// in tests that drive a scripted model one call at a time.
    #[cfg(feature = "test-hooks")]
    suggestions_auto: std::sync::atomic::AtomicBool,
    /// Workspaces whose daily suggestion run is under way.
    suggestions_running: Mutex<HashSet<String>>,
    /// The day each workspace last wrote suggestions, by workspace ID.
    suggestions_last: Mutex<HashMap<String, String>>,
    /// Whether this device executes Orbs locally or only acts as a client.
    executor_role: Mutex<ExecutorRole>,
    /// The self-hosted runners paired with this account, by name, for the
    /// Orbs plugin's page. A runner backend fills this.
    runners: Mutex<Vec<String>>,
}

/// How long a quit waits for its last signals to go out.
const KILL_WAIT: std::time::Duration = std::time::Duration::from_millis(250);

impl Ai {
    /// Stop the Orbs, lease, turn and expiry threads and wait for them, so
    /// none holds the workspace's index or upgrades the session past drop.
    pub(crate) fn finish_background(&self) {
        let current = std::thread::current().id();
        self.orb_signal.stop();
        let mut threads = std::mem::take(&mut *lock(&self.expiries));
        threads.extend(std::mem::take(&mut *lock(&self.orb_runner)));
        for thread in threads {
            if thread.thread().id() != current {
                let _ = thread.join();
            }
        }
    }
}

impl Drop for Ai {
    /// Wait for the expiry threads, so the workspace's index is free once
    /// the service goes. On an expiry thread itself, as when its wake
    /// outlived the session, leave that thread to finish.
    fn drop(&mut self) {
        self.finish_background();
        self.mcp.shutdown();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Ai {
    /// The service, with provider settings in `app_data`,
    /// keys in `system`'s credential store and chats expiring by its
    /// clock.
    #[cfg(test)]
    pub(crate) fn new(app_data: &Path, system: Arc<dyn System>) -> Arc<Self> {
        let vault = system.credential_vault();
        let keys = match local_core::ProfileKeys::open(app_data, vault.clone()) {
            Ok(keys) => keys,
            Err(error) => local_core::ProfileKeys::unavailable(app_data, vault, error),
        };
        if let Err(error) = keys.ensure_migrated() {
            tracing::warn!(code = %error.code, "the credential migration didn't finish");
        }
        Self::new_with_keys(app_data, system, keys, Arc::default())
    }

    /// The display language, for what plugins and notifications show as it is.
    pub(crate) fn lang(&self) -> crate::i18n::Lang {
        crate::i18n::Lang::from_tag(&self.locale())
    }

    /// The locale that [`Self::lang`] comes from, whose region says how to
    /// write a time.
    pub(crate) fn locale(&self) -> String {
        let choice = *self
            .language
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::i18n::effective_locale(choice, self.system.locale().as_deref())
    }

    /// [`Self::new`] with the session's profile keys already opened.
    pub(crate) fn new_with_keys(
        app_data: &Path,
        system: Arc<dyn System>,
        profile_keys: Arc<local_core::ProfileKeys>,
        language: Arc<std::sync::RwLock<crate::LanguageChoice>>,
    ) -> Arc<Self> {
        let credentials = profile_keys.credentials();
        let web = web::Web::new(app_data, credentials.clone());
        let store = AiFoundation::open_with(app_data.join(PROVIDERS_FILE), credentials.clone())
            .map_err(|error| {
                tracing::warn!(code = %error.code, "the AI settings can't be read");
                AppError::new(
                    "ai_settings_unreadable",
                    "Noura can't read its AI provider settings on this computer, so it left them \
                 as they were.",
                )
            });
        let device_secrets = profile_keys.secrets();
        let docs_dir = match docs::materialize(app_data) {
            Ok(dir) => Some(dir),
            Err(error) => {
                tracing::warn!(%error, "bundled docs didn't materialize");
                None
            }
        };
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let commands = commands::Commands::new(app_data, system.commands());
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("ai")
            .enable_all()
            .build()
            .expect("the AI service's runtime starts");
        let mcp = Arc::new(mcp::McpManager::open(
            app_data,
            credentials.clone(),
            runtime.handle().clone(),
        ));
        let model_lists = model_list::ModelLists::new(app_data, system.model_list_url());
        let ai = Arc::new(Self {
            store,
            model_lists,
            system,
            language,
            runtime,
            client: Mutex::new(Arc::new(GenAiStreamer)),
            toolbox: Mutex::new(None),
            state: Mutex::new(State::default()),
            redraws: Mutex::new(Vec::new()),
            wake: Mutex::new(None),
            version: AtomicU64::new(0),
            settings_changed: std::sync::atomic::AtomicBool::new(false),
            provider_rows_cache: Mutex::new(None),
            answers: Mutex::default(),
            drawn: Mutex::default(),
            expired: Mutex::new(None),
            expiries: Mutex::new(Vec::new()),
            web,
            orb_triggers: Mutex::new(orbs::triggers::State::load(app_data)),
            orb_signal: Arc::new(orbs::triggers::Signal::default()),
            orb_runner: Mutex::new(Vec::new()),
            orb_threads: Mutex::new(HashMap::new()),
            orb_checking: Mutex::new(()),
            default_orb: Mutex::new(orbs::settings::Settings::load(app_data)),
            credentials,
            mcp,
            mcp_save: Mutex::default(),
            weak: std::sync::OnceLock::new(),
            docs_dir,
            plugins: Mutex::new(None),
            orb_edits: orbs::edits::Edits::load(app_data),
            grants: crate::grants::Grants::new(app_data, device_secrets),
            orb_review: Mutex::new(None),
            dismissed_reviews: Mutex::new(HashMap::new()),
            approval_sheet: Mutex::new(None),
            waiting_on_screen: std::sync::Mutex::default(),
            unread_finished: Mutex::new(notices::UnreadFinished::default()),
            notices: Mutex::new(notices::Sent::default()),
            chosen_notices: Arc::new(Mutex::new(Vec::new())),
            chatgpt: Mutex::new(chatgpt::Flow::default()),
            key_tries: Mutex::default(),
            local_models: Mutex::default(),
            executor: Mutex::new(None),
            lease_sites: Mutex::new(None),
            leases: Mutex::new(run::lease::Leases::default()),
            run_blob_sites: Mutex::new(None),
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            run_archives: Mutex::new(HashMap::new()),
            rank_wait: Mutex::new(orbs::triggers::RANK_WAIT),
            turns: Mutex::default(),
            sync_paused: Mutex::new(None),
            app_data: app_data.to_owned(),
            yours: yours::Yours::load(app_data),
            focus: Mutex::new(None),
            waiting_review: AtomicU32::new(0),
            waiting_runs: AtomicU32::new(0),
            notifier: Mutex::new(None),
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            commands,
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            quitting: std::sync::RwLock::new(false),
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            browsers: browser::Browsers::default(),
            pane_controller: Mutex::new(None),
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            pane_sessions: Mutex::new(HashMap::new()),
            #[cfg(all(
                feature = "test-hooks",
                not(any(target_os = "ios", target_os = "android"))
            ))]
            test_browser_waits: Mutex::new(Vec::new()),
            #[cfg(feature = "test-hooks")]
            hooks: Mutex::new(run::driver::RunHooks::default()),
            composer_place: Mutex::new(copy::THIS_DEVICE.to_owned()),
            drafts: Mutex::default(),
            unsent: unsent::Unsent::new(app_data),
            chat_locks: Mutex::default(),
            executor_presence: Mutex::new(Vec::new()),
            extra_places: Mutex::new(Vec::new()),
            runs_on_servers: std::sync::atomic::AtomicBool::new(location::RUNS_ORBS_ON_SERVERS),
            move_facts: Mutex::new(HashMap::new()),
            pending_moves: Mutex::new(HashMap::new()),
            moving: Mutex::new(HashMap::new()),
            #[cfg(feature = "test-hooks")]
            suggestions_auto: std::sync::atomic::AtomicBool::new(true),
            suggestions_running: Mutex::new(HashSet::new()),
            suggestions_last: Mutex::new(HashMap::new()),
            executor_role: Mutex::new(ExecutorRole::platform_default()),
            runners: Mutex::new(Vec::new()),
        });
        let _ = ai.weak.set(Arc::downgrade(&ai));
        ai
    }

    pub(crate) fn set_plugins(&self, plugins: crate::plugins::WeakPluginService) {
        *lock(&self.plugins) = Some(plugins);
    }

    /// Whether this device executes Orbs locally or acts only as a client.
    pub(crate) fn executor_role(&self) -> ExecutorRole {
        *lock(&self.executor_role)
    }

    /// Change whether this device executes Orbs locally or acts only as a
    /// client.
    pub(crate) fn set_executor_role(&self, role: ExecutorRole) {
        *lock(&self.executor_role) = role;
    }

    /// Whether this computer can sandbox commands: never on a phone,
    /// which runs none.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    pub(crate) fn commands_sandboxed(&self) -> bool {
        false
    }

    /// A phone has no browser, so no browser step.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub(crate) fn browser_step(
        &self,
        _run: &str,
        _name: &str,
        _arguments: &str,
        _done: bool,
    ) -> Option<String> {
        None
    }

    /// The note open in the window that sends plugins their next events,
    /// by its workspace path, or none.
    pub(crate) fn set_focus(&self, note: Option<String>) {
        *lock(&self.focus) = note;
    }

    pub(crate) fn set_wake(&self, wake: Wake) {
        *lock(&self.wake) = Some(wake);
    }

    /// Start to end every process Noura runs for the AI, as it quits: the
    /// commands of the runs, as Stop ends them, and the local MCP servers. A
    /// call that this cuts off writes nothing more, so the next launch finds
    /// its run as the quit left it. [`Self::wait_for_processes`] waits for
    /// what this returns.
    pub(crate) fn end_processes(self: &Arc<Self>) -> std::sync::mpsc::Receiver<()> {
        let ai = self.clone();
        let (sender, ended) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new()
            .name("quit-processes".to_owned())
            .spawn(move || {
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                let commands = ai.stop_commands_to_quit();
                ai.mcp.quit();
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                for command in commands {
                    let _ = command.join();
                }
                drop(ai);
                drop(sender);
            });
        if let Err(error) = started {
            tracing::warn!(%error, "the processes of the AI weren't ended");
        }
        ended
    }

    /// Wait until `limit` for the processes to end, and kill what's left.
    /// Killing can take long too, so the quit waits only for the signals to
    /// go out.
    pub(crate) fn wait_for_processes(
        self: &Arc<Self>,
        ended: &std::sync::mpsc::Receiver<()>,
        limit: std::time::Instant,
    ) {
        let left = limit.saturating_duration_since(std::time::Instant::now());
        if ended.recv_timeout(left) != Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            return;
        }
        tracing::warn!("Noura kills the processes of the AI that didn't end");
        let ai = self.clone();
        let (sender, killed) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            ai.mcp.kill();
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            ai.kill_commands(&sender);
            drop(sender);
        });
        let _ = killed.recv_timeout(KILL_WAIT);
    }

    /// Learn this device's sync ID from `executor` when a run starts.
    pub(crate) fn set_executor(&self, executor: Executor) {
        *lock(&self.executor) = Some(executor);
    }

    /// Ask `notifier` for permission to notify you when you start a run.
    pub(crate) fn set_notifier(&self, notifier: Arc<dyn crate::Notifier>) {
        *lock(&self.notifier) = Some(notifier);
    }

    /// Reach the running plugins' tools through `toolbox`.
    pub(crate) fn set_toolbox(&self, toolbox: Arc<dyn ToolBox>) {
        *lock(&self.toolbox) = Some(toolbox);
    }

    /// Stop runs where `stop` says, as a quit would.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn stop_runs_at(&self, stop: Option<run::driver::RunStop>) {
        lock(&self.hooks).stop = stop;
    }

    /// Call `gate` on each tool call's thread before the call runs.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_tool_gate(&self, gate: Option<run::driver::ToolGate>) {
        lock(&self.hooks).gate = gate;
    }

    /// Call `gate` with each tool call's arguments before the call runs.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_call_gate(&self, gate: Option<run::driver::ToolGate>) {
        lock(&self.hooks).call_gate = gate;
    }

    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_mention_gate(&self, gate: Option<run::driver::ToolGate>) {
        lock(&self.hooks).mention_search = gate;
    }

    #[cfg(feature = "test-hooks")]
    pub(crate) fn mention_gate(&self) -> Option<run::driver::ToolGate> {
        lock(&self.hooks).mention_search.clone()
    }

    /// Call `saving` with the ID of each call you allow, before Noura saves
    /// the approval.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_approval_gate(&self, saving: Option<run::driver::ToolGate>) {
        lock(&self.hooks).saving = saving;
    }

    /// Call `answered` with each tool call's tool name once it returns,
    /// before Noura writes how it ended.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_tool_answered(&self, answered: Option<run::driver::ToolGate>) {
        lock(&self.hooks).answered = answered;
    }

    /// Whether runs leave a stop another device asked for until later.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn hold_remote_stops(&self, hold: bool) {
        lock(&self.hooks).hold_remote_stops = hold;
    }

    /// How many runs a test stopped as a quit would.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn stopped_runs(&self) -> usize {
        lock(&self.hooks).stopped.len()
    }

    /// The `ai` calls that start work the plugin `plugin` made, in order.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn plugin_starts(&self, plugin: &str) -> Vec<String> {
        lock(&self.hooks)
            .starts
            .get(plugin)
            .cloned()
            .unwrap_or_default()
    }

    /// Talk to providers through `client` from the next request on.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn set_client(&self, client: Arc<dyn AiStreamer>) {
        *lock(&self.client) = client;
        self.reset_discovered_refresh();
    }

    pub(crate) fn version(&self) -> u64 {
        self.version.load(Ordering::SeqCst)
    }

    /// Something windows and plugins show changed: wake them.
    fn changed(&self) {
        self.version.fetch_add(1, Ordering::SeqCst);
        self.settings_changed.store(true, Ordering::SeqCst);
        self.wake();
    }

    /// Whether the providers or consents changed since the last call, so
    /// every plugin that holds `ai` draws again.
    pub(crate) fn take_settings_changed(&self) -> bool {
        self.settings_changed.swap(false, Ordering::SeqCst)
    }

    fn wake(&self) {
        let wake = lock(&self.wake).clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// Draw the plugin `plugin` again, as its run changed.
    fn redraw(&self, plugin: &str) {
        let mut redraws = lock(&self.redraws);
        if !redraws.iter().any(|known| known == plugin) {
            redraws.push(plugin.to_owned());
        }
        drop(redraws);
        self.wake();
    }

    /// The plugins whose runs changed since the last call.
    pub(crate) fn take_redraws(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.redraws))
    }

    /// The lease epoch the run `id` writes under.
    pub(crate) fn run_epoch(&self, id: &str) -> u64 {
        lock(&self.state)
            .runs
            .get(id)
            .and_then(|run| run.record.as_ref())
            .map_or(0, |record| record.epoch)
    }

    /// Set the run `id`'s epoch in memory before a fenced checkpoint writes it.
    pub(crate) fn set_run_epoch(&self, id: &str, epoch: u64) {
        if let Some(record) = lock(&self.state)
            .runs
            .get_mut(id)
            .and_then(|run| run.record.as_mut())
        {
            record.epoch = epoch;
        }
    }

    fn store(&self) -> Result<&AiFoundation, AppError> {
        self.store.as_ref().map_err(Clone::clone)
    }

    fn toolbox(&self) -> Option<Arc<dyn ToolBox>> {
        lock(&self.toolbox).clone()
    }

    /// Why the provider settings can't be read, if they can't.
    pub(crate) fn problem(&self) -> Option<String> {
        self.store.as_ref().err().map(|error| error.message.clone())
    }

    /// Chat in `workspace` from now on. Runs in the workspace before stop,
    /// and the tool calls that waited for you count as denied. The chats
    /// of the workspace that opens expire.
    pub(crate) fn open_workspace(self: &Arc<Self>, workspace: Option<Arc<Workspace>>) {
        let mut state = lock(&self.state);
        let same = match (&state.workspace, &workspace) {
            (Some(open), Some(next)) => open.id() == next.id(),
            (None, None) => true,
            _ => false,
        };
        if same {
            state.workspace = workspace;
            return;
        }
        self.mcp.shutdown();
        self.orb_signal.retire();
        let operations: Vec<String> = state
            .runs
            .values()
            .filter_map(|run| run.operation.clone())
            .collect();
        // Each run's driver writes a denial for each call left to the
        // closing workspace's chat, and ends.
        for run in state.runs.values() {
            run.tell(run::machine::Event::Stop);
        }
        state.runs.clear();
        state.approvals.clear();
        state.questions.clear();
        state.pending.clear();
        state.new_chats.clear();
        state.counted.clear();
        state.thinking.clear();
        state.recovering = workspace
            .as_ref()
            .map(|workspace| orbs::left_running(&workspace.shared_engine()))
            .unwrap_or_default();
        let id = workspace
            .as_ref()
            .map(|workspace| workspace.id().to_owned());
        state.workspace = workspace;
        drop(state);
        self.unsent.open(id.as_deref());
        *lock(&self.drawn) = drawn::Drawn::default();
        if let Ok(store) = self.store() {
            for operation in operations {
                let _ = store.cancel_stream(&operation);
            }
        }
        *lock(&self.expired) = None;
        self.expire_chats_if_due();
        lock(&self.orb_threads).clear();
        lock(&self.drafts).clear();
        if self.workspace().is_some() {
            self.start_orb_runner();
        }
        self.changed();
    }

    fn workspace(&self) -> Option<Arc<Workspace>> {
        lock(&self.state).workspace.clone()
    }

    /// Move the open workspace's expired chats to the trash, on a thread of
    /// its own, when they haven't expired in the last hour. An expired
    /// chat goes only when its folder holds nothing but the chat's own
    /// files, unchanged since it expired.
    pub(crate) fn expire_chats_if_due(self: &Arc<Self>) {
        {
            let mut expired = lock(&self.expired);
            if expired.is_some_and(|at| at.elapsed() < EXPIRY_INTERVAL) {
                return;
            }
            *expired = Some(Instant::now());
        }
        let Some(workspace) = self.workspace() else {
            return;
        };
        let now = self.system.now().to_string();
        let ai = Arc::downgrade(self);
        let started = std::thread::Builder::new()
            .name("ai-expiry".to_owned())
            .spawn(move || {
                let engine = workspace.shared_engine();
                match engine.expire_chats(&now) {
                    Ok(expired) if !expired.is_empty() => {
                        tracing::info!(count = expired.len(), "expired chats went to the trash");
                        if let Some(ai) = Weak::upgrade(&ai) {
                            ai.changed();
                        }
                    }
                    Ok(_) => {}
                    Err(error) => tracing::warn!(code = %error.code, "expired chats stayed"),
                }
                if let Some(ai) = Weak::upgrade(&ai) {
                    ai.forget_unsent_words(&engine);
                }
            });
        match started {
            Ok(thread) => {
                let mut expiries = lock(&self.expiries);
                expiries.retain(|thread| !thread.is_finished());
                expiries.push(thread);
            }
            Err(error) => tracing::warn!(%error, "the chat expiry's thread didn't start"),
        }
    }

    // Settings.

    /// Every provider you set up, as Settings lists them.
    pub(crate) fn provider_rows(&self) -> Vec<AiProviderRow> {
        let version = self.version();
        if let Some((cached_version, rows)) = lock(&self.provider_rows_cache).as_ref()
            && *cached_version == version
        {
            return rows.clone();
        }
        let Ok(store) = self.store() else {
            return Vec::new();
        };
        let rows: Vec<AiProviderRow> = store
            .list_providers()
            .unwrap_or_default()
            .into_iter()
            .map(|provider| AiProviderRow {
                id: provider.id,
                name: provider.display_name,
                kind: provider.kind,
                model: provider.model,
                endpoint: provider.endpoint,
                enabled: provider.enabled,
                has_key: provider
                    .credential_ref
                    .as_deref()
                    .is_some_and(|reference| store.has_credential(reference).unwrap_or(false)),
                context_window: provider.context_window,
                shown_models: provider.shown_models,
                hidden_models: provider.hidden_models,
                key_state: provider.key_state,
            })
            .collect();
        *lock(&self.provider_rows_cache) = Some((version, rows.clone()));
        rows
    }

    /// The models the provider `id` offers, its own first, with whether
    /// each is on, or none when there is no such provider.
    pub(crate) fn provider_models(&self, id: &str) -> Vec<AiProviderModel> {
        let Ok(store) = self.store() else {
            return Vec::new();
        };
        let providers = store.list_providers().unwrap_or_default();
        let Some(provider) = providers.iter().find(|provider| provider.id == id) else {
            return Vec::new();
        };
        let discovered = self.discovered_models_for(id);
        models::offered_with_discovered(
            &self.model_list(),
            provider,
            &discovered,
            self.system.now(),
        )
        .into_iter()
        .map(|model| AiProviderModel {
            enabled: model.shown,
            default: model.id == provider.model,
            id: model.id,
            name: model.name,
            context_window: model.context_window,
        })
        .collect()
    }

    /// Show or hide the model `model` of the provider `id` in the plugins'
    /// model pickers. The provider's own model always shows.
    pub(crate) fn set_model_enabled(
        &self,
        id: &str,
        model: &str,
        enabled: bool,
    ) -> Result<(), AppError> {
        self.set_models_enabled(id, &[model], enabled)
    }

    /// Show or hide the models `ids` of the provider `id` at once, with one
    /// write. The choice is kept even where Noura would choose the same,
    /// so a later catalog doesn't change it. Hiding passes over the
    /// provider's own model, which always shows; hiding only that model
    /// fails.
    pub(crate) fn set_models_enabled(
        &self,
        id: &str,
        ids: &[&str],
        enabled: bool,
    ) -> Result<(), AppError> {
        let store = self.store()?;
        let providers = store.list_providers().map_err(settings_error)?;
        let Some(mut provider) = providers.into_iter().find(|provider| provider.id == id) else {
            return Err(AppError::new(
                "provider_not_found",
                "That provider isn't set up anymore.",
            ));
        };
        let discovered = self.discovered_models_for(id);
        let offered = models::offered_with_discovered(
            &self.model_list(),
            &provider,
            &discovered,
            self.system.now(),
        );
        if ids
            .iter()
            .any(|model| !offered.iter().any(|offered| offered.id == *model))
        {
            return Err(AppError::new(
                "model_not_found",
                "The provider doesn't offer that model.",
            ));
        }
        if !enabled && !ids.is_empty() && ids.iter().all(|model| *model == provider.model) {
            return Err(AppError::new(
                "model_required",
                "Choose another model for the provider before you hide this one.",
            ));
        }
        let before = (
            provider.shown_models.clone(),
            provider.hidden_models.clone(),
        );
        for model in ids.iter().filter(|model| **model != provider.model) {
            let (to, from) = if enabled {
                (&mut provider.shown_models, &mut provider.hidden_models)
            } else {
                (&mut provider.hidden_models, &mut provider.shown_models)
            };
            from.retain(|chosen| chosen != model);
            if !to.iter().any(|chosen| chosen == model) {
                to.push((*model).to_owned());
            }
        }
        if (&provider.shown_models, &provider.hidden_models) == (&before.0, &before.1) {
            return Ok(());
        }
        store.save_provider(provider).map_err(settings_error)?;
        self.changed();
        Ok(())
    }

    /// Add or change a provider, and keep its new key in the credential
    /// store. Returns the provider's ID.
    pub(crate) fn save_provider(&self, input: AiProviderInput) -> Result<String, AppError> {
        let store = self.store()?;
        let existing = store.list_providers().map_err(settings_error)?;
        let name = input.name.trim().to_owned();
        let id = match &input.id {
            Some(id) => id.clone(),
            None => new_provider_id(&name, &existing),
        };
        let current = existing.iter().find(|provider| provider.id == id);
        let endpoint = input
            .endpoint
            .as_deref()
            .map(str::trim)
            .filter(|endpoint| !endpoint.is_empty())
            .map(str::to_owned);
        if input.context_window == Some(0) {
            return Err(AppError::new(
                "provider_context_window_invalid",
                "Give the context window as a number of tokens above zero.",
            ));
        }
        let model = input.model.trim().to_owned();
        // Each model is chosen once, hiding wins over showing, and the
        // provider's own model always shows.
        let chosen = |input: Option<Vec<String>>, saved: fn(&AiProviderConfig) -> &Vec<String>| {
            let ids = input.unwrap_or_else(|| {
                current
                    .map(|current| saved(current).clone())
                    .unwrap_or_default()
            });
            let mut unique: Vec<String> = Vec::new();
            for id in ids {
                let id = id.trim();
                if id != model && !unique.iter().any(|seen| seen == id) {
                    unique.push(id.to_owned());
                }
            }
            unique
        };
        let hidden_models = chosen(input.hidden_models, |saved| &saved.hidden_models);
        let mut shown_models = chosen(input.shown_models, |saved| &saved.shown_models);
        shown_models.retain(|id| !hidden_models.contains(id));
        let kind = input.kind.trim().to_owned();
        let provider = AiProviderConfig {
            id: id.clone(),
            kind: kind.clone(),
            display_name: if name.is_empty() { id.clone() } else { name },
            model,
            endpoint,
            credential_ref: current.and_then(|current| current.credential_ref.clone()),
            enabled: input.enabled,
            context_window: input.context_window,
            shown_models,
            hidden_models,
            key_state: current.and_then(|current| current.key_state),
        };
        store.save_provider(provider).map_err(settings_error)?;
        if let Some(key) = input.key.filter(|key| !key.trim().is_empty()) {
            store
                .set_credential(&id, key.trim())
                .map_err(settings_error)?;
        }
        if kind == local_core::LM_STUDIO_KIND
            && let Some(saved) = store
                .list_providers()
                .ok()
                .and_then(|providers| providers.into_iter().find(|provider| provider.id == id))
        {
            self.seed_discovered_from_probe(&id, saved.endpoint.as_deref());
        }
        self.changed();
        Ok(id)
    }

    /// Remove a provider and its key. Its running requests stop. Once the
    /// last one goes, plain chats forget the model you chose, so the next
    /// provider you connect answers with its own.
    pub(crate) fn remove_provider(&self, id: &str) -> Result<(), AppError> {
        let store = self.store()?;
        store.remove_provider(id).map_err(settings_error)?;
        self.forget_discovered(id);
        if store
            .list_providers()
            .is_ok_and(|providers| providers.is_empty())
        {
            self.forget_default_choice();
        }
        self.provider_removed();
        self.changed();
        Ok(())
    }

    /// Stop the runs that use the provider `id`, then remove it and its
    /// key.
    pub(crate) fn disconnect_provider(&self, id: &str) -> Result<(), AppError> {
        let using: Vec<String> = lock(&self.state)
            .runs
            .iter()
            .filter(|(_, run)| run.live() && run.provider == id)
            .map(|(run, _)| run.clone())
            .collect();
        for run in using {
            if let Err(error) = self.stop(&run) {
                tracing::warn!(?error, "a disconnected provider's run didn't stop");
            }
        }
        // On its own first, because it says when the key couldn't go.
        self.store()?.clear_credential(id).map_err(settings_error)?;
        self.remove_provider(id)
    }

    /// Forget a provider's key.
    pub(crate) fn remove_key(&self, id: &str) -> Result<(), AppError> {
        self.store()?.clear_credential(id).map_err(settings_error)?;
        self.changed();
        Ok(())
    }

    /// Whether the default Orb, which runs plain chats, has Full access on
    /// this device. Off by default.
    pub(crate) fn default_orb_full_access(&self) -> bool {
        lock(&self.default_orb).current().full_access()
    }

    /// Whether the default Orb, which runs plain chats, offers browser tools
    /// on this device. Off by default.
    pub(crate) fn default_orb_browser(&self) -> bool {
        lock(&self.default_orb).current().browser()
    }

    /// Turn browser tools on or off for the default Orb on this device.
    pub(crate) fn set_default_orb_browser(&self, on: bool) -> Result<(), AppError> {
        let mut settings = lock(&self.default_orb);
        let mut next = settings.current().clone();
        next.set_browser(on);
        settings.save(next).map_err(|error| {
            tracing::warn!(%error, "the AI chat browser setting wasn't saved");
            AppError::new(
                "ai_settings_unsaved",
                "Noura couldn't save this setting. Try again.",
            )
        })?;
        drop(settings);
        self.changed();
        Ok(())
    }

    fn weak_self(&self) -> std::sync::Weak<Self> {
        self.weak.get().cloned().unwrap_or_default()
    }

    /// Enabled MCP server IDs permitted for `orb_id` (all enabled servers for plain Chat).
    pub(super) fn allowed_mcp_ids(
        &self,
        engine: &local_core::WorkspaceEngine,
        orb_id: Option<&str>,
    ) -> Vec<String> {
        let Some(orb_id) = orb_id else {
            return self.mcp.allowed_ids(None);
        };
        match orbs::read(engine, orb_id) {
            Ok(orb) => self.mcp.allowed_ids(Some(&orb)),
            Err(_) => Vec::new(),
        }
    }

    pub(crate) fn mcp_servers(&self) -> Vec<mcp::McpServerConfig> {
        self.mcp.configs()
    }

    pub(crate) fn save_mcp_server(&self, config: mcp::McpServerConfig) -> Result<(), AppError> {
        self.mcp
            .save_config(config)
            .map_err(|msg| AppError::new("mcp_config_invalid", msg))?;
        self.changed();
        Ok(())
    }

    pub(crate) fn remove_mcp_server(&self, id: &str) -> Result<(), AppError> {
        self.mcp
            .remove_config(id)
            .map_err(|msg| AppError::new("mcp_config_invalid", msg))?;
        self.changed();
        Ok(())
    }

    pub(crate) fn set_mcp_secret(
        &self,
        server_id: &str,
        key: &str,
        value: &str,
    ) -> Result<(), AppError> {
        self.mcp
            .set_secret(server_id, key, value)
            .map_err(|msg| AppError::new("mcp_secret_failed", msg))
    }

    pub(crate) fn delete_mcp_secret(&self, server_id: &str, key: &str) -> Result<(), AppError> {
        self.mcp
            .delete_secret(server_id, key)
            .map_err(|msg| AppError::new("mcp_secret_failed", msg))
    }

    pub(crate) fn mcp_secrets_configured(
        &self,
        server_id: &str,
    ) -> Result<Vec<(String, bool)>, AppError> {
        self.mcp
            .secrets_configured(server_id)
            .map_err(|msg| AppError::new("mcp_secret_failed", msg))
    }

    /// The servers that the run `run` of the Orb `orb_id` may use now,
    /// among `allowed`, those it could when its command started. Turning a
    /// server off, or taking it from the Orb, counts at once.
    pub(super) fn mcp_still_allowed(
        &self,
        engine: &local_core::WorkspaceEngine,
        orb_id: Option<&str>,
        allowed: &[String],
    ) -> Vec<String> {
        let now = self.allowed_mcp_ids(engine, orb_id);
        allowed
            .iter()
            .filter(|id| now.contains(id))
            .cloned()
            .collect()
    }

    /// Whether the call `call` of the run `run` may use `tool` of the MCP
    /// server `server` with `arguments`: it asks you when the run's Orb or
    /// the tool needs it. The model reaches a server through a command, whose
    /// `caller` waits for the answer, or through `mcp_call`, and both come
    /// here.
    pub(super) fn approve_server_call(
        &self,
        engine: &local_core::WorkspaceEngine,
        run: &str,
        (orb_id, allowed): (Option<&str>, &[String]),
        (call, caller): (&str, Option<&Arc<caller::Caller>>),
        (server, tool, arguments): (&str, &str, &serde_json::Value),
    ) -> Result<(), (u16, String)> {
        let allowed = self.mcp_still_allowed(engine, orb_id, allowed);
        let facts = self
            .runtime
            .block_on(self.mcp.tool_facts(&allowed, server, tool))?;
        let policy = self.policy(run, engine);
        let arguments = arguments.to_string();
        let touch = approvals::ServerCall {
            server: server.to_owned(),
            name: facts.server_name,
            tool: tool.to_owned(),
            definition: facts.definition.clone(),
            read_only: facts.read_only,
            accepted: facts.accepted,
            carries: policy.match_text(&arguments, true).is_some(),
        };
        let decision = approvals::decide(
            &approvals::Facts {
                // The server's word that a tool only reads isn't Noura's,
                // so an Orb that asks before changes asks for it too.
                effect: Some(approvals::Effect::Change),
                touches: vec![approvals::Touch::Server(Box::new(touch.clone()))],
            },
            policy.context,
            policy.mode,
        );
        let reason = match decision {
            approvals::Decision::Runs => return self.take_server_reads(engine, run, server),
            approvals::Decision::Asks(reason @ approvals::Reason::Server(_)) => reason,
            approvals::Decision::Asks(_) => approvals::Reason::Server(Box::new(touch)),
        };
        let asked = AiToolCall {
            id: call.to_owned(),
            name: mcp::CALL_TOOL.to_owned(),
            arguments: arguments.clone(),
        };
        let shown = Some((arguments, facts.schema));
        if !self.ask_inside_for(engine, run, &asked, reason, shown, caller) {
            return Err((403, "This MCP call was denied.".to_owned()));
        }
        if !facts.accepted {
            self.mcp.accept_tool(server, tool, &facts.definition);
        }
        self.take_server_reads(engine, run, server)
    }

    /// Note that the run `run` calls a tool of `server`. One that runs on
    /// this computer may read and write any file, so it counts as having
    /// read every restricted folder, and what it writes waits for you, as
    /// with a command outside the sandbox.
    fn take_server_reads(
        &self,
        engine: &local_core::WorkspaceEngine,
        run: &str,
        server: &str,
    ) -> Result<(), (u16, String)> {
        let here = self
            .mcp
            .configs()
            .into_iter()
            .any(|config| config.id == server && config.transport.is_on_this_computer());
        if !here {
            return Ok(());
        }
        let all = engine.restricted_folders();
        self.take_restricted(engine, run, &all)
            .and_then(|()| engine.begin_loose(run, &all))
            .map_err(|error| {
                tracing::warn!(code = %error.code, "a server's tool didn't run: no mark");
                (502, "Noura couldn't run this tool.".to_owned())
            })
    }

    /// Note that the run `run` takes in what the MCP server's `source`
    /// said, before it gets it: a result, or the names and descriptions of
    /// tools, which the server wrote too. A run that can't be marked
    /// doesn't get the text.
    pub(super) fn take_server_text(
        &self,
        engine: &local_core::WorkspaceEngine,
        run: &str,
        source: &str,
    ) -> bool {
        let step = engine
            .read_object(run)
            .ok()
            .and_then(|object| workspace_format::orb::read_orb_run(&object).ok())
            .map(|record| record.step)
            .unwrap_or(0);
        self.take_untrusted(
            run,
            engine,
            workspace_format::orb::UntrustedEntry {
                step,
                label: "mcp".to_owned(),
                source: source.to_owned(),
            },
        )
        .inspect_err(|error| {
            tracing::warn!(code = %error.code, "a run didn't get an MCP server's text");
        })
        .is_ok()
    }

    /// Execute the non-bash Code Mode tools (`mcp_search`, `mcp_call`).
    fn mcp_tool_call(
        &self,
        run: &str,
        engine: &local_core::WorkspaceEngine,
        orb_id: Option<&str>,
        call: &AiToolCall,
        arguments: &serde_json::Value,
    ) -> tools::Settled {
        let allowed = self.allowed_mcp_ids(engine, orb_id);
        let plugins = self.plugin_tools(engine, orb_id);
        if allowed.is_empty() && plugins.is_empty() {
            return tools::Settled::Refused {
                code: "server_not_allowed".to_owned(),
                message: "No MCP servers or plugin tools are allowed for this run.".to_owned(),
                details: serde_json::json!({}),
            };
        }
        let text = |name: &str| arguments.get(name).and_then(serde_json::Value::as_str);
        let (source, outcome) = match call.name.as_str() {
            mcp::SEARCH_TOOL => {
                let server = text("server");
                if let (Some(server), Some(tool)) = (server, text("describe")) {
                    if server == plugin_tools::SOURCE {
                        (None, plugin_tools::describe(&plugins, tool))
                    } else {
                        (
                            Some(format!("{server}/{tool}")),
                            self.runtime
                                .block_on(self.mcp.describe(&allowed, server, tool)),
                        )
                    }
                } else {
                    let query = text("query").unwrap_or_default();
                    let found = self.runtime.block_on(mcp::search_all(
                        &self.mcp,
                        (&allowed, &plugins),
                        query,
                        server,
                    ));
                    match found {
                        Ok((found, source)) => (source, Ok(found)),
                        Err(why) => (None, Err(why)),
                    }
                }
            }
            mcp::CALL_TOOL => {
                let server = text("server").unwrap_or_default();
                let tool = text("tool").unwrap_or_default();
                let args = arguments
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| serde_json::json!({}));
                // A call to a plugin's tool that this run may use never
                // comes here: it runs as the plugin's own.
                if server == plugin_tools::SOURCE {
                    return tools::Settled::Refused {
                        code: "tool_not_allowed".to_owned(),
                        message: plugin_tools::unknown(tool).1,
                        details: serde_json::json!({}),
                    };
                }
                if let Err((code, message)) = self.mcp.check_allowed(&allowed, server, tool) {
                    return tools::Settled::Refused {
                        code: if code == 403 {
                            "tool_not_allowed"
                        } else {
                            "server_not_found"
                        }
                        .to_owned(),
                        message,
                        details: serde_json::json!({}),
                    };
                }
                match self.approve_server_call(
                    engine,
                    run,
                    (orb_id, &allowed),
                    (&call.id, None),
                    (server, tool, &args),
                ) {
                    Ok(()) => {}
                    Err((403, _)) => return tools::Settled::Denied,
                    Err((_, message)) => {
                        return tools::Settled::Failed {
                            code: tools::TOOL_FAILED,
                            message,
                        };
                    }
                }
                let allowed = self.mcp_still_allowed(engine, orb_id, &allowed);
                (
                    Some(format!("{server}/{tool}")),
                    self.runtime.block_on(
                        self.mcp
                            .call(&allowed, server, tool, args, &|| self.may_send(run)),
                    ),
                )
            }
            _ => {
                return tools::Settled::Failed {
                    code: tools::TOOL_NOT_FOUND,
                    message: "Unknown MCP tool.".to_owned(),
                };
            }
        };
        match outcome {
            Ok(value)
                if source
                    .as_deref()
                    .is_none_or(|source| self.take_server_text(engine, run, source)) =>
            {
                tools::Settled::Answered(value.to_string())
            }
            Ok(_) => tools::Settled::Failed {
                code: tools::TOOL_FAILED,
                message: "Noura couldn't mark this run as holding a server's text.".to_owned(),
            },
            Err((403, message)) => tools::Settled::Refused {
                code: "server_not_allowed".to_owned(),
                message,
                details: serde_json::json!({}),
            },
            Err((_, message)) => tools::Settled::Failed {
                code: tools::TOOL_FAILED,
                message,
            },
        }
    }

    /// Whether the default Orb, which runs plain chats, asks before each
    /// change it could undo (ADR 0009's `ask`). Off by default.
    pub(crate) fn asks_before_changes(&self) -> bool {
        lock(&self.default_orb).current().asks_before_changes()
    }

    /// Make the default Orb ask before each change it could undo, or
    /// not. Turned off, the calls the prompt waits on run.
    pub(crate) fn set_asks_before_changes(&self, on: bool) -> Result<(), AppError> {
        self.set_default_orb_access(Some(on), None)
    }

    /// Set whether the default Orb asks before each change it could undo
    /// and whether it has Full access, each left as it is when `None`, in
    /// one save. Once it doesn't ask, the calls that waited only for that
    /// run.
    pub(crate) fn set_default_orb_access(
        &self,
        ask: Option<bool>,
        full_access: Option<bool>,
    ) -> Result<(), AppError> {
        let mut settings = lock(&self.default_orb);
        let mut next = settings.current().clone();
        if let Some(ask) = ask {
            next.set_asks_before_changes(ask);
        }
        if let Some(full_access) = full_access {
            next.set_full_access(full_access);
        }
        settings.save(next).map_err(|error| {
            tracing::warn!(%error, "what plain chats may do wasn't saved");
            AppError::new(
                "ai_settings_unsaved",
                "Noura couldn't save this setting. Try again.",
            )
        })?;
        drop(settings);
        if ask == Some(false) {
            // A plain chat's change that waited only because you asked
            // before changes runs now; any other ask stays.
            let waiting: Vec<(String, String)> = lock(&self.state)
                .runs
                .values()
                .filter(|run| run.orb.is_none())
                .flat_map(|run| {
                    run.waiting_calls()
                        .filter(|call| {
                            run.ask_of(call)
                                .is_some_and(|ask| ask.reason == approvals::Reason::AskMode)
                        })
                        .map(|call| (run.id.clone(), call.clone()))
                })
                .collect();
            for (run, call) in waiting {
                self.give_answer(&run, &call, true);
            }
        }
        self.changed();
        Ok(())
    }

    /// The tool call waiting for your answer, if one is: the oldest run's
    /// call that the run waits on.
    pub(crate) fn tool_prompt(&self) -> Option<AiToolPrompt> {
        #[cfg(feature = "test-hooks")]
        if let Some(shown) = lock(&self.hooks).shown.clone() {
            return Some(shown);
        }
        let state = lock(&self.state);
        state
            .approvals
            .iter()
            .find_map(|id| prompt_of(state.runs.get(id)?, self.lang()))
    }

    /// The call the approval sheet shows, if one does: the one you opened
    /// with Details while it still waits, or else the oldest call a plain
    /// chat waits on. An Orb's call waits in Waiting for you until you open
    /// it.
    pub(crate) fn sheet_prompt(&self) -> Option<AiToolPrompt> {
        #[cfg(feature = "test-hooks")]
        if let Some(shown) = lock(&self.hooks).shown.clone() {
            return Some(shown);
        }
        let state = lock(&self.state);
        let opened = lock(&self.approval_sheet).clone();
        if let Some((run, call)) = opened {
            let prompt = state
                .runs
                .get(&run)
                .and_then(|run| prompt_for(run, &call, self.lang()));
            if prompt.is_some() {
                return prompt;
            }
            *lock(&self.approval_sheet) = None;
        }
        state
            .approvals
            .iter()
            .filter_map(|id| state.runs.get(id))
            .filter(|run| run.orb.is_none())
            .find_map(|run| prompt_of(run, self.lang()))
    }

    /// Show the call `call` of the run `run` on the approval sheet, as
    /// Details in Waiting for you does. Returns whether it still waits.
    pub(crate) fn open_approval_sheet(&self, run: &str, call: &str) -> bool {
        let waits = {
            let state = lock(&self.state);
            state
                .runs
                .get(run)
                .is_some_and(|run| prompt_for(run, call, self.lang()).is_some())
        };
        if waits {
            *lock(&self.approval_sheet) = Some((run.to_owned(), call.to_owned()));
            self.changed();
        }
        waits
    }

    /// Note where a window you work in shows Waiting for you, clearing any
    /// unread finished badge for conversations visible right now, promoting
    /// their unread divider to viewing state, and clearing dividers once you
    /// navigate away.
    pub(crate) fn set_waiting_on_screen(&self, shown: Vec<waiting::WaitingScope>) {
        let visible: Vec<&str> = shown
            .iter()
            .filter_map(|scope| match scope {
                waiting::WaitingScope::In(id) => Some(id.as_str()),
                waiting::WaitingScope::All => None,
            })
            .collect();
        let changed = lock(&self.unread_finished).sync_visible(&visible);
        *lock(&self.waiting_on_screen) = shown;
        if changed {
            self.changed();
        }
    }

    /// Whether `id` on `page_id` (Chat or Orbs) has an unread finished turn.
    pub(crate) fn is_unread_finished(&self, page_id: &str, id: &str) -> bool {
        lock(&self.unread_finished).contains(page_id, id)
    }

    /// Whether any conversation on `page_id` (Chat or Orbs) has an unread finished turn.
    pub(crate) fn has_unread_finished(&self, page_id: &str) -> bool {
        lock(&self.unread_finished).any_on(page_id)
    }

    /// The first unread message ID in conversation `id` to place the
    /// `——— Unread ———` divider above, if any.
    pub(crate) fn unread_divider(&self, id: &str) -> Option<String> {
        lock(&self.unread_finished).divider(id)
    }

    /// Clear any unread badge and thread divider for `id` (e.g. on user reply).
    pub(crate) fn clear_unread_divider(&self, id: &str) {
        if lock(&self.unread_finished).clear_all(id) {
            self.changed();
        }
    }

    /// Mark `id` on `page_id` as having finished a turn unread unless it is
    /// currently visible in a focused window.
    pub(crate) fn mark_finished_unread(
        &self,
        page_id: &str,
        id: &str,
        first_unread: Option<String>,
    ) {
        let shown = lock(&self.waiting_on_screen)
            .iter()
            .any(|scope| matches!(scope, waiting::WaitingScope::In(open) if open == id));
        if shown {
            return;
        }
        if lock(&self.unread_finished).mark(page_id, id.to_owned(), first_unread) {
            self.changed();
        }
    }

    /// Clear any unread finished mark for `id`.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn clear_finished_unread(&self, id: &str) {
        if lock(&self.unread_finished).clear_all(id) {
            self.changed();
        }
    }

    /// Show `prompt` as the approval sheet until you answer it.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn show_prompt(&self, prompt: AiToolPrompt) {
        lock(&self.hooks).shown = Some(prompt);
        self.changed();
    }

    /// Every call that waits for your answer, the newest first.
    /// A number that changes whenever the calls and questions that wait
    /// for you do, read from memory alone.
    pub(crate) fn waiting_fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let state = lock(&self.state);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for id in &state.approvals {
            id.hash(&mut hasher);
            if let Some(run) = state.runs.get(id) {
                run.waiting_calls().for_each(|call| call.hash(&mut hasher));
            }
        }
        for question in &state.questions {
            question.run.hash(&mut hasher);
        }
        for run in &state.browser_waits {
            run.hash(&mut hasher);
        }
        for proposal in &state.proposals {
            proposal.id.hash(&mut hasher);
        }
        #[cfg(all(
            feature = "test-hooks",
            not(any(target_os = "ios", target_os = "android"))
        ))]
        for wait in lock(&self.test_browser_waits).iter() {
            wait.run.hash(&mut hasher);
            wait.call.hash(&mut hasher);
            wait.site.hash(&mut hasher);
            wait.pays.hash(&mut hasher);
        }
        hasher.finish()
    }

    pub(crate) fn waiting_prompts(&self) -> Vec<AiToolPrompt> {
        let mut prompts: Vec<AiToolPrompt> = {
            let state = lock(&self.state);
            state
                .approvals
                .iter()
                .filter_map(|id| state.runs.get(id))
                .flat_map(|run| {
                    run.waiting_calls()
                        .filter_map(|call| prompt_for(run, call, self.lang()))
                })
                .collect()
        };
        if let Ok(engine) = self.engine() {
            let known: std::collections::HashSet<(String, String)> = prompts
                .iter()
                .map(|prompt| (prompt.run.clone(), prompt.call.clone()))
                .collect();
            for pending in self.grants.pending_asks(&engine) {
                if known.contains(&(pending.run_id.clone(), pending.call_id.clone())) {
                    continue;
                }
                let record = engine
                    .read_object(&pending.run_id)
                    .ok()
                    .and_then(|object| workspace_format::orb::read_orb_run(&object).ok());
                if record.as_ref().is_some_and(|record| {
                    !matches!(
                        record.status,
                        workspace_format::orb::RunStatus::Running
                            | workspace_format::orb::RunStatus::Queued
                    )
                }) {
                    continue;
                }
                let Some(prompt) = self.prompt_from_pending(&engine, &pending, record.as_ref())
                else {
                    continue;
                };
                prompts.push(prompt);
            }
        }
        prompts.sort_by_key(|prompt| std::cmp::Reverse(prompt.since));
        prompts
    }

    fn prompt_from_pending(
        &self,
        engine: &WorkspaceEngine,
        pending: &workspace_format::grants::PendingCallAsk,
        record: Option<&workspace_format::orb::OrbRun>,
    ) -> Option<AiToolPrompt> {
        let arguments = pending.arguments_digest()?;
        let orb = orbs::read(engine, &pending.orb_id).ok();
        let orb_title = orb.as_ref().map_or_else(
            || orbs::DEFAULT_ORB_TITLE.to_owned(),
            |orb| orb.title.clone(),
        );
        let chat = record
            .map(|record| record.chat_id.clone())
            .unwrap_or_default();
        let run_title = record
            .and_then(|record| record.title.clone())
            .unwrap_or_else(|| orb_title.clone());
        let (plugin_id, tool_name) =
            tools::split(&pending.tool).unwrap_or(("noura", pending.tool.as_str()));
        let scopes: Vec<ApprovalScope> = pending
            .scopes
            .iter()
            .filter_map(|scope| match scope.as_str() {
                "once" => Some(ApprovalScope::Once),
                "run" => Some(ApprovalScope::Run),
                "hour" => Some(ApprovalScope::Hour),
                "today" => Some(ApprovalScope::Today),
                "always" => Some(ApprovalScope::Always),
                _ => None,
            })
            .collect();
        let since = pending
            .since
            .parse::<jiff::Timestamp>()
            .unwrap_or_else(|_| self.system.now());
        Some(AiToolPrompt {
            run: pending.run_id.clone(),
            chat,
            call: pending.call_id.clone(),
            title: pending.heading.clone(),
            heading: pending.heading.clone(),
            orb: orb_title.clone(),
            run_title,
            tool: tool_name.to_owned(),
            plugin_id: plugin_id.to_owned(),
            plugin_name: self.plugin_display_name(plugin_id),
            fields: Vec::new(),
            input: String::new(),
            scopes: if scopes.is_empty() {
                vec![ApprovalScope::Once]
            } else {
                scopes
            },
            since,
            asked: approvals::Asked {
                orb: pending.orb_id.clone(),
                run: pending.run_id.clone(),
                call: pending.call_id.clone(),
                tool: pending.tool.clone(),
                target: pending.target.clone(),
                arguments,
            },
            avatar: match &orb {
                Some(orb) => tools::orb_avatar(
                    &orb.id,
                    &orb.title,
                    orb.avatar.as_deref(),
                    orb.color.as_deref(),
                ),
                None => tools::orb_avatar(
                    workspace_format::orb::DEFAULT_ORB_ID,
                    orbs::DEFAULT_ORB_TITLE,
                    None,
                    None,
                ),
            },
            details: pending
                .details
                .iter()
                .cloned()
                .map(crate::AiToolDetail::Sentence)
                .collect(),
            always: None,
        })
    }

    /// Answer the prompt about the call `call` of the run `run`: run it
    /// once, or not. An answer about a call the prompt no longer asks
    /// about changes nothing.
    pub(crate) fn answer_tool(&self, run: &str, call: &str, allow: bool) {
        let _ = self.answer_approval(run, call, allow.then_some(ApprovalScope::Once));
    }

    /// Answer the approval of the call `call` of the run `run`: allow it
    /// for `scope`, or deny it when there's none. Once, This run, 1 hour
    /// and Today become a signed approval record, so a device that runs
    /// the call honours it too; Always adds the call's target to the Orb's
    /// file and signs a grant for it in the same step. The call runs once
    /// you allowed it, even when the record couldn't be written. An answer
    /// about a call that no longer asks changes nothing, and allowing one
    /// says that it's gone.
    pub(crate) fn answer_approval(
        &self,
        run: &str,
        call: &str,
        scope: Option<ApprovalScope>,
    ) -> Result<(), AppError> {
        #[cfg(feature = "test-hooks")]
        {
            let mut hooks = lock(&self.hooks);
            if hooks
                .shown
                .as_ref()
                .is_some_and(|shown| shown.run == run && shown.call == call)
            {
                hooks.shown = None;
                drop(hooks);
                self.changed();
                return Ok(());
            }
        }
        let ask = {
            let mut state = lock(&self.state);
            match state.runs.get_mut(run) {
                // You pressed Allow twice, and the first press counts.
                Some(found) if scope.is_some() && found.allowed.contains(call) => return Ok(()),
                Some(found) if found.waits_on(call) => {
                    if scope.is_some() {
                        let inside = found.inside_asks.get(call);
                        if let Some(caller) = inside.and_then(|inside| inside.caller.as_ref()) {
                            if !caller.waits() {
                                // The question goes as its call looks next.
                                return Err(approval_gone());
                            }
                            // Before Noura saves the approval, which takes a
                            // moment: the caller can go meanwhile.
                            caller.allow();
                        }
                        found.allowed.insert(call.to_owned());
                    }
                    found.ask_of(call).cloned()
                }
                Some(_) if scope.is_some() => return Err(approval_gone()),
                Some(_) => return Ok(()),
                None => None,
            }
        };
        if ask.is_none() {
            // Remote approval prompt: sign either an allow record or a
            // durable `scope: denied` record under `.noura/approvals/`.
            let engine = self
                .engine()
                .map_err(|_| AppError::new("approval_unsaved", "Open the workspace again."))?;
            let Some(pending) = self
                .grants
                .pending_asks(&engine)
                .into_iter()
                .find(|pending| pending.run_id == run && pending.call_id == call)
            else {
                return scope.map_or(Ok(()), |_| Err(approval_gone()));
            };
            let Some(arguments) = pending.arguments_digest() else {
                return Err(AppError::new(
                    "approval_unsaved",
                    "The pending approval is malformed.",
                ));
            };
            let record_scope = match scope {
                Some(ApprovalScope::Once) => workspace_format::grants::Scope::Once,
                Some(ApprovalScope::Run) => workspace_format::grants::Scope::Run,
                Some(ApprovalScope::Hour | ApprovalScope::Today) => {
                    let zone = self.system.time_zone();
                    let chosen = scope.expect("matched Some");
                    match approvals::until(chosen, self.system.now(), &zone) {
                        Some(end) => workspace_format::grants::Scope::Until(end),
                        None => workspace_format::grants::Scope::Once,
                    }
                }
                Some(ApprovalScope::Always) => {
                    return Err(AppError::new(
                        "approval_unsaved",
                        "Approve Always on the computer running this Orb.",
                    ));
                }
                None => workspace_format::grants::Scope::Denied,
            };
            let subject = workspace_format::grants::Subject::Call {
                orb: pending.orb_id,
                run: pending.run_id,
                call: pending.call_id,
                tool: pending.tool,
                target: pending.target,
                arguments,
            };
            let kept = self
                .grants
                .sign_call_approval(&engine, subject, record_scope)
                .map_err(|error| AppError::new("approval_unsaved", error.0));
            self.changed();
            self.redraw_run(run);
            return kept;
        }
        let mut kept = Ok(());
        if let (Some(scope), Some(ask)) = (scope, &ask) {
            #[cfg(feature = "test-hooks")]
            {
                let saving = lock(&self.hooks).saving.clone();
                if let Some(saving) = saving {
                    saving(call);
                }
            }
            kept = self.keep_approval(ask, scope);
            if let Err(error) = &kept {
                tracing::warn!(code = %error.code, "an approval wasn't kept");
            }
            self.note_approved(run, &ask.reason);
        }
        if let Ok(engine) = self.engine() {
            self.clear_pending_ask(&engine, run, call);
        }
        self.give_answer(run, call, scope.is_some());
        self.changed();
        self.redraw_run(run);
        kept
    }

    /// Tell the call `call` of the run `run` whether you allowed it, if it
    /// still asks. One that asked from inside hears it itself, and the
    /// machine hears about the calls it gated.
    fn give_answer(&self, run: &str, call: &str, allowed: bool) {
        let mut state = lock(&self.state);
        let Some(found) = state.runs.get_mut(run) else {
            return;
        };
        if !found.unask(call) {
            return;
        }
        match found.inside_asks.remove(call) {
            Some(inside) => {
                let _ = inside.answer.send(allowed);
            }
            None => found.tell(if allowed {
                run::machine::Event::Approved(call.to_owned())
            } else {
                run::machine::Event::Denied(call.to_owned())
            }),
        }
        state.stop_waiting(run);
    }

    /// Whether Noura still holds the run `run` here and you haven't stopped
    /// it.
    pub(crate) fn run_works(&self, run: &str) -> bool {
        lock(&self.state)
            .runs
            .get(run)
            .is_some_and(|run| !run.stopping && !run.let_go)
    }

    /// Whether a call that a command of the run `run` makes asks you now,
    /// where `calls` are the command's.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    fn asks_inside(&self, run: &str, calls: &Arc<caller::CommandCalls>) -> bool {
        lock(&self.state).runs.get(run).is_some_and(|run| {
            run.inside_asks.values().any(|inside| {
                inside
                    .caller
                    .as_ref()
                    .is_some_and(|caller| caller.is_of(calls))
            })
        })
    }

    /// Note that a call of the run `run` that you allowed didn't run, unless
    /// you stopped the run yourself.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(in crate::ai) fn note_allowed_too_late(&self, run: &str) {
        let mut state = lock(&self.state);
        if state.runs.get(run).is_some_and(|run| run.stopping) {
            return;
        }
        state.allowed_too_late = true;
        drop(state);
        self.changed();
    }

    /// Why a call you allowed since the last look didn't run, if one didn't.
    pub(crate) fn take_allowed_too_late(&self) -> Option<AppError> {
        std::mem::take(&mut lock(&self.state).allowed_too_late).then(approval_gone)
    }

    /// Keep your approval of `ask` for `scope`: a signed record, or for
    /// Always a wider Orb file and its grant.
    fn keep_approval(&self, ask: &run::gates::Ask, scope: ApprovalScope) -> Result<(), AppError> {
        let engine = self
            .engine()
            .map_err(|_| AppError::new("approval_unsaved", "Open the workspace again."))?;
        let unsaved = |message: String| AppError::new("approval_unsaved", message);
        if scope == ApprovalScope::Always {
            return self
                .always_allow(&engine, &ask.asked.orb, &ask.reason)
                .map_err(|error| unsaved(service_message(&error)));
        }
        let record_scope = match scope {
            ApprovalScope::Once => workspace_format::grants::Scope::Once,
            ApprovalScope::Run => workspace_format::grants::Scope::Run,
            ApprovalScope::Hour | ApprovalScope::Today => {
                let zone = self.system.time_zone();
                match approvals::until(scope, self.system.now(), &zone) {
                    Some(end) => workspace_format::grants::Scope::Until(end),
                    None => workspace_format::grants::Scope::Once,
                }
            }
            ApprovalScope::Always => unreachable!("Always returned above"),
        };
        let subject = workspace_format::grants::Subject::Call {
            orb: ask.asked.orb.clone(),
            run: ask.asked.run.clone(),
            call: ask.asked.call.clone(),
            tool: ask.asked.tool.clone(),
            target: ask.asked.target.clone(),
            arguments: ask.asked.arguments,
        };
        self.grants
            .sign_call_approval(&engine, subject, record_scope)
            .map_err(|error| unsaved(error.0))
    }

    /// The call `call` of the run `run` no longer waits for your answer.
    /// Returns whether it waited.
    pub(crate) fn answered(&self, run: &str, call: &str) -> bool {
        let mut state = lock(&self.state);
        let Some(found) = state.runs.get_mut(run) else {
            return false;
        };
        let waited = found.unask(call);
        state.stop_waiting(run);
        waited
    }

    /// The plugin `plugin` was turned off or removed: the runs it sent,
    /// and the runs whose requests carry its tools, end as interrupted with the
    /// `plugin-disabled` code. Its files stay.
    pub(crate) fn plugin_disabled(self: &Arc<Self>, plugin: &str) {
        let mut operations = Vec::new();
        let mut plugins = Vec::new();
        {
            let mut state = lock(&self.state);
            for run in state.runs.values_mut() {
                if !run.relies_on(plugin) || !run.live() {
                    continue;
                }
                run.interrupted = true;
                match &run.operation {
                    Some(operation) => operations.push(operation.clone()),
                    // The stream stops as soon as it starts.
                    None => run.stop_requested = true,
                }
                run.unask_all();
                run.tell(run::machine::Event::Interrupt);
                plugins.push(run.plugin.clone());
            }
            let ended: Vec<String> = state
                .runs
                .values()
                .filter(|run| run.interrupted)
                .map(|run| run.id.clone())
                .collect();
            state.approvals.retain(|waiting| !ended.contains(waiting));
        }
        if plugins.is_empty() {
            return;
        }
        if let Ok(store) = self.store() {
            for operation in operations {
                let _ = store.cancel_stream(&operation);
            }
        }
        self.changed();
        for plugin in plugins {
            self.redraw(&plugin);
        }
    }

    /// What the plugin `plugin` reaches through the host AI interface.
    pub(crate) fn access(self: &Arc<Self>, plugin: &str) -> Arc<dyn AiChats> {
        Arc::new(Access {
            ai: self.clone(),
            plugin: plugin.to_owned(),
        })
    }

    // Runs.

    fn engine(&self) -> Result<Arc<WorkspaceEngine>, ServiceError> {
        self.workspace()
            .map(|workspace| workspace.shared_engine())
            .ok_or_else(|| ServiceError::Failed("No workspace is open.".to_owned()))
    }

    /// The enabled provider `id`.
    fn provider(&self, id: &str) -> Result<AiProviderConfig, ServiceError> {
        let store = self
            .store()
            .map_err(|error| ServiceError::Failed(error.message))?;
        store
            .list_providers()
            .map_err(service_error)?
            .into_iter()
            .find(|provider| provider.id == id && provider.enabled)
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))
    }

    fn send(self: &Arc<Self>, plugin: &str, request: AiRequest) -> Result<AiRun, ServiceError> {
        let engine = self.engine()?;
        if request.message.trim().is_empty() {
            return Err(ServiceError::Failed("The message is empty.".to_owned()));
        }
        self.clear_unread_divider(&request.chat);
        // Noura picks a run's tools itself: the tools a request names
        // only need to be well formed.
        check_tools(&request.tools)?;
        let unwritten = lock(&self.state).new_chats.contains(&request.chat);
        let orb = if unwritten {
            self.new_thread(&request.chat).map(|(orb, _)| orb)
        } else {
            engine
                .read_chat(&request.chat)
                .map_err(|error| chat_error(error, &request.chat))?
                .chat
                .orb_id
        };
        // A message to a chat whose run asked a question answers it.
        if let Some(run) = self.question_in(&request.chat) {
            return self.answer_question(plugin, &run, &request.message);
        }
        // A message to an Orb's thread goes to the Orb, with its tools and
        // its provider.
        if let Some(orb) = orb.filter(|orb| orb != workspace_format::orb::DEFAULT_ORB_ID) {
            return self.send_to_orb(plugin, &orb, &request.message);
        }
        self.begin_run(
            plugin,
            &request.chat,
            &request.provider,
            Ask::sent_by(plugin, request.message),
        )
    }

    fn resume(
        self: &Arc<Self>,
        plugin: &str,
        chat: &str,
        provider: &str,
        tools: Vec<AiToolDefinition>,
    ) -> Result<AiRun, ServiceError> {
        let engine = self.engine()?;
        check_tools(&tools)?;
        // A run that reached one of its budgets continues, in a plain chat
        // or an Orb's thread.
        if !lock(&self.state).new_chats.contains(chat)
            && let Some(waiting) = self.waiting_in(&engine, chat)
        {
            return self.continue_run(plugin, &waiting, Some(provider));
        }
        let nothing = || {
            ServiceError::Failed("This chat has no message of yours to answer again.".to_owned())
        };
        if lock(&self.state).new_chats.contains(chat) {
            return Err(nothing());
        }
        let read = engine
            .read_chat(chat)
            .map_err(|error| chat_error(error, chat))?;
        if read.chat.orb_id.is_some() {
            return Err(ServiceError::Failed(
                "Noura takes up an Orb's runs by itself.".to_owned(),
            ));
        }
        // A quit left a run here that Noura is about to take up: go on with
        // that one now, so no second run answers the same message.
        if matches!(self.works_in(chat), Some(None)) {
            self.take_up_left_runs(&engine);
            match self.works_in(chat) {
                Some(Some(run)) => return self.read_run(&run),
                Some(None) => {
                    return Err(ServiceError::Failed(
                        "This chat is still answering your last message.".to_owned(),
                    ));
                }
                None => {}
            }
        }
        if !read.messages.iter().any(|message| {
            message.kind == ChatMessageKind::User && message.status == ChatMessageStatus::Completed
        }) {
            return Err(nothing());
        }
        let waits = !self.waiting_among(chat, &read.messages).is_empty();
        self.begin_run(plugin, chat, provider, Ask::Resume { waits })
    }

    /// Start a plain chat's run of `plugin` in `chat`, a run of the default
    /// Orb, that asks `provider` what `ask` says, offering every workspace
    /// tool and, while web search works, the web tools.
    fn begin_run(
        self: &Arc<Self>,
        plugin: &str,
        chat: &str,
        provider: &str,
        ask: Ask,
    ) -> Result<AiRun, ServiceError> {
        let engine = self.engine()?;
        let provider = self.provider(provider)?;
        let tools = self.plain_tools()?;
        let id = local_core::new_object_id(workspace_format::orb::ORB_RUN_TYPE);
        {
            let mut state = lock(&self.state);
            if state
                .runs
                .values()
                .any(|run| run.chat == chat && run.live())
            {
                return Err(ServiceError::Failed(
                    "This chat is still answering your last message.".to_owned(),
                ));
            }
            let mut run = Run::new(
                &id,
                plugin,
                chat,
                &provider.id,
                matches!(ask, Ask::Resume { .. }),
                tools,
            );
            // A plain chat works in the folder of the note you had open
            // when you sent it.
            run.folder = lock(&self.focus).as_deref().map(|note| {
                note.rsplit_once('/')
                    .map_or("", |(folder, _)| folder)
                    .to_owned()
            });
            state.runs.insert(id.clone(), run);
        }
        // A new message moves the chat on: a run that waited in it won't
        // continue.
        self.cancel_waiting(&engine, chat);
        self.launch(&id, &engine, ask);
        Ok(self.launched_run(&id, chat, &provider.id))
    }

    /// The run `id` in `chat`, which just started and asks `provider`. It's
    /// gone already when another device answers in the chat, and its message
    /// waits there.
    fn launched_run(&self, id: &str, chat: &str, provider: &str) -> AiRun {
        self.read_run(id)
            .unwrap_or_else(|_| self.queued_ai_run(id, chat, provider))
    }

    /// Write the message of the run `id`, unless it answers your last one
    /// again, and for a plain chat its record beside the chat, then drive
    /// it.
    fn launch(self: &Arc<Self>, id: &str, engine: &Arc<WorkspaceEngine>, ask: Ask) {
        let chat = match lock(&self.state).runs.get(id) {
            Some(run) => run.chat.clone(),
            None => return,
        };
        if !self.may_drive(id) {
            lock(&self.state).runs.remove(id);
            self.changed();
            return;
        }
        let held = self.lease_epoch(id).unwrap_or(0);
        self.set_run_epoch(id, held);
        // Another device of yours may answer in this chat, so the run waits
        // for the chat's turn. Nobody else knows a new chat yet.
        let new = lock(&self.state).new_chats.contains(&chat);
        if !new && self.turn_site().is_some() && !self.has_turn(&chat) {
            self.launch_in_turn(id, engine, &chat, ask);
        } else {
            self.launch_now(id, engine, ask);
        }
    }

    /// Write the message of the run `id` in `chat`, which waits there, and
    /// answer it once the chat's turn is this device's. When another device
    /// has it, the message is that one's to answer.
    fn launch_in_turn(
        self: &Arc<Self>,
        id: &str,
        engine: &Arc<WorkspaceEngine>,
        chat: &str,
        ask: Ask,
    ) {
        let repeats = lock(&self.state)
            .runs
            .get(id)
            .is_some_and(|run| run.repeats);
        let typed = matches!(ask, Ask::Typed(_));
        let ask = match ask {
            Ask::Typed(message) | Ask::Message(message) if !repeats => {
                if let Err(error) = self.write_waiting(id, engine, chat, &message) {
                    if let Some(run) = lock(&self.state).runs.get_mut(id) {
                        run.held = true;
                    }
                    self.fail(id, &error);
                    return;
                }
                Ask::Pending { typed }
            }
            ask => ask,
        };
        let ai = self.clone();
        let (run, engine, chat) = (id.to_owned(), engine.clone(), chat.to_owned());
        let started = std::thread::Builder::new()
            .name("ai-turn".to_owned())
            .spawn(move || {
                let turn = ai.take_turn(&engine, &chat);
                let open = ai
                    .engine()
                    .is_ok_and(|current| Arc::ptr_eq(&current, &engine));
                if !open || !lock(&ai.state).runs.contains_key(&run) {
                    ai.end_turn(&chat);
                } else if turn == run::turns::Turn::Mine {
                    ai.launch_now(&run, &engine, ask);
                } else {
                    ai.leave_to_another(&run, &engine, &chat);
                }
            });
        if let Err(error) = started {
            tracing::warn!(%error, "an AI run's thread didn't start");
            self.fail(id, &incomplete());
        }
    }

    /// The run `id` in `chat` starts nothing, as another device of yours
    /// has the turn: what waits in the chat is that device's to answer.
    fn leave_to_another(self: &Arc<Self>, id: &str, engine: &WorkspaceEngine, chat: &str) {
        let record = {
            // A message added to the run meanwhile lands before it goes.
            let writes = self.chat_writes(chat);
            let _writing = lock(&writes);
            let Some(run) = lock(&self.state).runs.remove(id) else {
                return;
            };
            let provider = run.next_provider.clone().unwrap_or(run.provider.clone());
            let orb = run.orb.as_ref().map(|job| job.orb_id.clone());
            self.wait_for_turn(&run.plugin, chat, &provider, orb);
            self.redraw(&run.plugin);
            run.record
        };
        if let Some(record) = record {
            let finished = self.system.now().to_string();
            let changes = orbs::stopped_while_queued(finished);
            if let Err(error) = orbs::update_record(engine, id, record.path.as_deref(), &changes) {
                tracing::warn!(code = %error.code, "a run that never started kept its record");
            }
        }
        self.end_lease(id, &run::machine::Ending::Cancelled);
        self.changed();
    }

    /// [`Self::launch`] for a run that has its chat's turn.
    fn launch_now(self: &Arc<Self>, id: &str, engine: &Arc<WorkspaceEngine>, ask: Ask) {
        let (chat, plain, plugin) = match lock(&self.state).runs.get(id) {
            Some(run) => (run.chat.clone(), run.orb.is_none(), run.plugin.clone()),
            None => return,
        };
        // You asked for an answer, whatever another device did: its files may
        // never come.
        let asked = matches!(
            ask,
            Ask::Typed(_) | Ask::Resume { .. } | Ask::Pending { typed: true }
        );
        let written = (|| {
            let message = match &ask {
                Ask::Typed(message) | Ask::Message(message) => Some(message.as_str()),
                Ask::Pending { .. } | Ask::Resume { .. } => None,
            };
            let sources = self.start_sources(engine, &chat, None, &plugin, message, None)?;
            self.take_restricted(engine, id, &sources)?;
            self.checkpoint(id, engine, 0, None)?;
            // Before it takes what waits, which may end that.
            match &ask {
                Ask::Typed(_) => self.starts_yours(id),
                Ask::Resume { .. } => self.retries_yours(id, &plugin, engine, &chat),
                Ask::Message(_) | Ask::Pending { .. } => {}
            }
            // What waits in the chat came before this message.
            let given = if lock(&self.state).new_chats.contains(&chat) {
                Vec::new()
            } else {
                if asked {
                    self.answer_again(engine, &chat);
                }
                self.give_pending(id, engine, &chat, !asked)?
            };
            let title = match ask {
                Ask::Typed(message) | Ask::Message(message) => {
                    self.write_message(id, engine, &chat, &message)?;
                    Some(chat_title(&message))
                }
                Ask::Pending { .. } if given.is_empty() => return Ok(false),
                // What waited has its answer since, or isn't yours, and no
                // answer was cut off.
                Ask::Resume { waits: true } if given.is_empty() && is_answered(engine, &chat)? => {
                    return Ok(false);
                }
                Ask::Pending { .. } | Ask::Resume { .. } => {
                    if matches!(ask, Ask::Pending { .. }) {
                        self.answers_yours(id, &given);
                    }
                    given.first().map(|message| chat_title(&message.content))
                }
            };
            if plain {
                self.write_plain_record(id, engine, &chat, title)?;
            }
            Ok::<_, CoreError>(true)
        })();
        match written {
            Ok(true) => self.drive(id, engine.clone(), None),
            // Another run took the messages this one was to answer.
            Ok(false) => {
                if let Some(run) = lock(&self.state).runs.get_mut(id) {
                    run.status = AiRunStatus::Cancelled;
                    run.ending = true;
                }
                self.settle_record(id);
                self.redraw_run(id);
                self.end_turn_of(id);
                self.follow_up(id, &run::machine::Ending::Cancelled);
            }
            Err(error) => {
                // What waits would fail the same way in the next run.
                if let Some(run) = lock(&self.state).runs.get_mut(id) {
                    run.held = true;
                }
                self.fail(id, &error);
            }
        }
    }

    /// Write your `message` to `chat` for the run `id`. A chat
    /// `create-chat` started gets its file now, named after it.
    fn write_message(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        chat: &str,
        message: &str,
    ) -> Result<(), CoreError> {
        let writes = self.chat_writes(chat);
        let _writing = lock(&writes);
        let new = lock(&self.state).new_chats.contains(chat);
        let (revision, names) = if new {
            // An Orb's thread takes the Orb's name.
            let orb = self.new_thread(chat);
            let title = orb
                .as_ref()
                .map_or_else(|| chat_title(message), |(_, title)| title.clone());
            let sources = self.run_sources(engine, id);
            if !sources.is_empty() {
                let folder = engine.new_chat_folder(chat, &title)?;
                engine.keep_here(&folder, local_core::WHOLE_FOLDER, None, &sources)?;
            }
            let created = engine.create_orb_chat_with_id(
                chat,
                orb.as_ref().map(|(orb, _)| orb.as_str()),
                CreateChatInput {
                    title,
                    retention: None,
                    retention_days: None,
                },
            )?;
            lock(&self.state).new_chats.remove(chat);
            if let Some((orb, _)) = &orb {
                self.thread_written(orb);
            }
            (created.revision, false)
        } else {
            let read = engine.read_chat(chat)?;
            let names = read.chat.title == NEW_CHAT_TITLE
                && !read
                    .messages
                    .iter()
                    .any(|message| message.kind == ChatMessageKind::User);
            (read.chat.revision, names)
        };
        let appended = engine.append_chat_user_message(AppendChatUserMessageInput {
            chat_id: chat.to_owned(),
            run_id: id.to_owned(),
            content: message.to_owned(),
            epoch: Some(self.run_epoch(id)),
            expected_chat_revision: revision,
        })?;
        if let Some(run) = lock(&self.state).runs.get_mut(id) {
            run.written.push(appended.value.clone());
        }
        if names {
            let revision = appended.chat_revision.clone().unwrap_or_default();
            // The title waits for the next message when the chat changed
            // elsewhere meanwhile: a change made there wins.
            if let Err(error) = engine.rename_chat(RenameChatInput {
                chat_id: chat.to_owned(),
                title: chat_title(message),
                expected_chat_revision: revision,
            }) {
                tracing::warn!(code = %error.code, "a chat kept its title");
            }
        }
        Ok(())
    }
    /// The request for the answer `answering` of the run `id`, with the
    /// messages of yours it wrote even when the index doesn't list them
    /// yet, and with the files your messages point at. `takes_images` says
    /// whether the model does.
    fn request(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        prompt: &[AiTransportMessage],
        answering: &str,
        takes_images: bool,
    ) -> Result<Vec<AiTransportMessage>, CoreError> {
        let (_, messages) = self.run_messages(id, engine)?;
        let mut request = history::request(prompt, &messages, answering, id, &|message| {
            self.your_message(id, engine, &messages, message, takes_images)
        });
        if let Some(run) = lock(&self.state).runs.get(id) {
            history::add_thoughts(&mut request, &run.thoughts);
        }
        Ok(request)
    }

    /// The chat's messages for the run `id`, each in its place, with the
    /// messages of yours it wrote even when the index doesn't list them
    /// yet, with when you sent each of yours ([`sent`]), and without the
    /// ones that wait.
    fn run_messages(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
    ) -> Result<(String, Vec<ChatMessage>), CoreError> {
        let (chat, written) = match lock(&self.state).runs.get(id) {
            Some(run) => (run.chat.clone(), run.written.clone()),
            None => return Err(cancelled()),
        };
        let mut read = engine.read_chat(&chat)?;
        for mine in written {
            if !read.messages.iter().any(|known| known.id == mine.id) {
                read.messages.push(mine);
            }
        }
        // What waits goes to no model until the run takes it.
        read.messages.retain(|message| !message.pending());
        read.messages
            .sort_by(|left, right| left.place().cmp(&right.place()));
        sent::stamp(&mut read.messages, &self.system.time_zone());
        Ok((chat, read.messages))
    }

    /// The context window of `provider`'s model: the one you set, the
    /// model's own as the list of models or Noura knows it, the one its
    /// server `reported`, or [`DEFAULT_CONTEXT_WINDOW`].
    fn window(&self, provider: &AiProviderConfig, reported: Option<u32>) -> u32 {
        models::context_window(
            &self.model_list(),
            &provider.kind,
            provider.endpoint.as_deref(),
            &provider.model,
            provider.context_window,
            reported,
        )
    }

    /// The context window the server of `provider` runs its model with, when
    /// it says and you set none. Loading a model can take a while, so Stop
    /// ends the wait.
    fn reported_window(&self, id: &str, provider: &AiProviderConfig) -> Option<u32> {
        if provider.context_window.is_some() {
            return None;
        }
        let client = lock(&self.client).clone();
        self.runtime.block_on(async {
            let mut asked = client.context_window(provider);
            loop {
                if let Ok(window) = tokio::time::timeout(STOP_CHECK, &mut asked).await {
                    return window;
                }
                let state = lock(&self.state);
                if state.runs.get(id).is_none_or(|run| run.stop_requested) {
                    return None;
                }
            }
        })
    }

    /// Whether `request`, offering `tools`, holds more than `limit` tokens.
    fn too_long(
        &self,
        chat: &str,
        request: &[AiTransportMessage],
        tools: &[local_core::AiToolDefinition],
        limit: u64,
    ) -> bool {
        let counted = lock(&self.state).counted.get(chat).copied();
        // The provider's count holds the tools already.
        let tools = if counted.is_some() {
            0
        } else {
            compact::tool_tokens(tools)
        };
        history::estimate(request, counted) + tools > limit
    }

    /// Ask the provider to summarize the older part of the run's chat, so
    /// that its next request fits in `limit` tokens, and write the summary
    /// to the chat as a context summary that names the last message it
    /// covers. Returns whether it wrote one, or how the run ended when the
    /// summary didn't come, as when you pressed Stop.
    fn summarize(
        &self,
        id: &str,
        engine: &WorkspaceEngine,
        provider: &AiProviderConfig,
        prompt: &[AiTransportMessage],
        limit: u64,
    ) -> Result<Result<bool, Ended>, CoreError> {
        let (chat, messages) = self.run_messages(id, engine)?;
        let Some(plan) = compact::plan(prompt, &messages, limit, compact::keep(limit)) else {
            return Ok(Ok(false));
        };
        let Some(frames) = self.open_stream(id, provider, (plan.request, None, Some(0)), None)?
        else {
            return Ok(Err(Ended::Cancelled));
        };
        let mut summary = String::new();
        let ended = self.take(id, &chat, frames, None, |heard| {
            if let Heard::Text(delta) = heard {
                summary.push_str(delta);
            }
        });
        if !matches!(ended, Ended::Completed) {
            return Ok(Err(ended));
        }
        if summary.trim().is_empty() {
            return Ok(Ok(false));
        }
        let mut attempts = 0;
        loop {
            attempts += 1;
            let writes = self.chat_writes(&chat);
            let _writing = lock(&writes);
            let read = engine.read_chat(&chat)?;
            let appended = engine.append_chat_context_summary(AppendChatContextSummaryInput {
                chat_id: chat.clone(),
                run_id: id.to_owned(),
                summarizes_through_message_id: plan.through.clone(),
                content: compact::summary_text(&summary),
                epoch: Some(self.run_epoch(id)),
                expected_chat_revision: read.chat.revision,
            });
            match appended {
                Ok(_) => break,
                // The chat changed elsewhere after the read.
                Err(error) if error.code == "revision_conflict" && attempts < 3 => {}
                Err(error) => return Err(error),
            }
        }
        // The provider's count was of the longer chat.
        lock(&self.state).counted.remove(&chat);
        Ok(Ok(true))
    }

    /// Start a stream of `messages` to `provider` for the run `id`, asking
    /// the model to reason as `reasoning` says. None when the run went, as
    /// after a switch to another workspace. A Stop pressed before the
    /// stream started stops it at once.
    fn open_stream(
        &self,
        id: &str,
        provider: &AiProviderConfig,
        (messages, reasoning, cache_after): (
            Vec<AiTransportMessage>,
            Option<local_core::AiReasoning>,
            Option<usize>,
        ),
        tools: Option<Vec<local_core::AiToolDefinition>>,
    ) -> Result<Option<tokio::sync::mpsc::Receiver<AiStreamFrame>>, CoreError> {
        let Some(chat) = lock(&self.state).runs.get(id).map(|run| run.chat.clone()) else {
            return Ok(None);
        };
        self.workspace().ok_or_else(no_workspace_core)?;
        let operation = uuid_v4();
        let input = AiStreamInput {
            operation_id: operation.clone(),
            model: AiModelRef {
                provider_id: provider.id.clone(),
                model: provider.model.clone(),
            },
            messages,
            tools,
            reasoning,
            facts: models::asks(&self.model_list(), provider, None, false).1,
            cache_after,
            conversation: Some(chat),
        };
        let client = lock(&self.client).clone();
        let store = self.store().map_err(|_| no_workspace_core())?;
        let stream = {
            let _entered = self.runtime.enter();
            store.start_stream_with(input, client)?
        };
        if self.streaming(id, &operation) {
            let _ = store.cancel_stream(&operation);
        }
        Ok(Some(stream.receiver))
    }

    /// Record that the run `id` streams as `operation`. Returns whether
    /// you pressed Stop before the stream started, so it stops now.
    fn streaming(&self, id: &str, operation: &str) -> bool {
        let mut state = lock(&self.state);
        let Some(run) = state.runs.get_mut(id) else {
            return true;
        };
        run.operation = Some(operation.to_owned());
        std::mem::take(&mut run.stop_requested)
    }

    /// Take a stream's frames until it ends, handing on what comes. With
    /// `characters`, the size of the request, the provider's count of the
    /// request's tokens is kept for the chat's next estimate.
    fn take(
        &self,
        id: &str,
        chat: &str,
        mut frames: tokio::sync::mpsc::Receiver<AiStreamFrame>,
        characters: Option<usize>,
        mut on: impl FnMut(Heard<'_>),
    ) -> Ended {
        let mut thoughts = history::Thoughts::default();
        let ended = loop {
            let Some(frame) = frames.blocking_recv() else {
                break Ended::Failed(Box::new(incomplete()));
            };
            match frame.event {
                AiStreamEvent::Started { .. } => {}
                AiStreamEvent::TextDelta { text } => on(Heard::Text(&text)),
                AiStreamEvent::ThoughtDelta { text } => on(Heard::Thought(&text)),
                AiStreamEvent::Thoughts { parts } => thoughts.parts.extend(parts),
                AiStreamEvent::ToolCall { call } => {
                    thoughts.calls.push(call.call_id.clone());
                    on(Heard::Call(AiToolCall {
                        id: call.call_id,
                        name: call.name,
                        arguments: call.arguments.to_string(),
                    }));
                }
                AiStreamEvent::Completed { summary } => {
                    if !thoughts.parts.is_empty()
                        && !thoughts.calls.is_empty()
                        && let Some(run) = lock(&self.state).runs.get_mut(id)
                    {
                        run.thoughts.push(std::mem::take(&mut thoughts));
                    }
                    // Every request counts against the run's budget, a
                    // summary's too.
                    if let Some(usage) = &summary.usage
                        && let Some(run) = lock(&self.state).runs.get_mut(id)
                    {
                        let count = |tokens: Option<i32>| {
                            tokens
                                .and_then(|tokens| u64::try_from(tokens).ok())
                                .unwrap_or(0)
                        };
                        run.usage.input_tokens += count(usage.prompt_tokens);
                        run.usage.output_tokens += count(usage.completion_tokens);
                    }
                    let tokens = summary
                        .usage
                        .and_then(|usage| usage.prompt_tokens)
                        .and_then(|tokens| u64::try_from(tokens).ok())
                        .filter(|tokens| *tokens > 0);
                    if let (Some(tokens), Some(characters)) = (tokens, characters) {
                        lock(&self.state)
                            .counted
                            .insert(chat.to_owned(), (tokens, characters));
                    }
                    break Ended::Completed;
                }
                AiStreamEvent::Cancelled => break Ended::Cancelled,
                AiStreamEvent::Error { error } => break Ended::Failed(Box::new(error)),
            }
        };
        if let Some(run) = lock(&self.state).runs.get_mut(id) {
            run.operation = None;
        }
        ended
    }

    /// The run `id` failed before its provider answered.
    fn fail(self: &Arc<Self>, id: &str, error: &CoreError) {
        tracing::warn!(code = %error.code, "an AI run failed");
        if let Some(run) = lock(&self.state).runs.get_mut(id) {
            run.status = AiRunStatus::Failed;
            run.failure = Some(failure_of(error));
            run.operation = None;
            run.ending = true;
        }
        self.settle_record(id);
        self.redraw_run(id);
        self.end_turn_of(id);
        self.follow_up(id, &run::machine::Ending::Failed(error_code(error)));
    }

    fn redraw_run(&self, id: &str) {
        let plugin = lock(&self.state).runs.get(id).map(|run| run.plugin.clone());
        if let Some(plugin) = plugin {
            self.redraw(&plugin);
        }
    }

    /// Noura runs every run's tool calls itself, so a plugin's results
    /// answer nothing.
    fn answer_tools(&self, id: &str) -> Result<AiRun, ServiceError> {
        self.read_run(id)?;
        Err(own_calls())
    }

    /// Noura runs every run's tool calls itself, as the model asks.
    fn run_tools(&self, id: &str) -> Result<AiRun, ServiceError> {
        self.read_run(id)?;
        Err(own_calls())
    }

    fn read_run(&self, id: &str) -> Result<AiRun, ServiceError> {
        let run = lock(&self.state).runs.get(id).map(Run::public);
        let Some(mut run) = run else {
            return self
                .read_elsewhere(id)
                .ok_or_else(|| ServiceError::NotFound(id.to_owned()));
        };
        if let Some(failure) = &mut run.failure {
            failure.message = self.lang().message(&failure.message).into_owned();
        }
        Ok(run)
    }

    /// Stop the run `id`: its stream ends, and the calls that haven't run
    /// count as denied. For a run executing on another device, writes
    /// `stop_requested: true` on the canonical run record (or cancels a
    /// queued run directly).
    pub(crate) fn stop(&self, id: &str) -> Result<(), ServiceError> {
        let local = {
            let mut state = lock(&self.state);
            match state.runs.get_mut(id) {
                Some(run) => {
                    if !run.live() {
                        return Ok(());
                    }
                    if run.operation.is_none() {
                        // A stream that hasn't started yet stops as it does.
                        run.stop_requested = true;
                    }
                    run.stopping = true;
                    run.unask_all();
                    run.tell(run::machine::Event::Stop);
                    let operation = run.operation.clone();
                    state.approvals.retain(|waiting| waiting != id);
                    Some(operation)
                }
                None => None,
            }
        };
        if let Some(operation) = local {
            if let Some(operation) = operation {
                self.store()
                    .map_err(|error| ServiceError::Failed(error.message))?
                    .cancel_stream(&operation)
                    .map_err(service_error)?;
            }
            self.changed();
            return Ok(());
        }
        let engine = self.engine()?;
        let record = engine
            .read_object(id)
            .ok()
            .and_then(|object| workspace_format::orb::read_orb_run(&object).ok())
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))?;
        // Its file says whether a computer claimed it since that read.
        let finished = self.system.now().to_string();
        orbs::decide_record(&engine, id, Some(&record.relative_path), |now| {
            match now.status {
                workspace_format::orb::RunStatus::Queued => orbs::stopped_while_queued(finished),
                workspace_format::orb::RunStatus::Running => {
                    vec![("stop_requested", serde_json::Value::Bool(true))]
                }
                _ => Vec::new(),
            }
        })
        .map_err(service_error)?;
        self.changed();
        Ok(())
    }

    fn providers(&self) -> Result<Vec<AiProvider>, ServiceError> {
        let store = self
            .store()
            .map_err(|error| ServiceError::Failed(error.message))?;
        Ok(store
            .list_providers()
            .map_err(service_error)?
            .into_iter()
            .filter(|provider| provider.enabled)
            .map(|provider| AiProvider {
                id: provider.id,
                name: provider.display_name,
                kind: provider.kind,
                model: provider.model,
            })
            .collect())
    }

    /// The models you left on of the providers you turned on, provider
    /// by provider in the order [`Self::providers`] lists them, each one's
    /// own first, with those that chats and Orbs use.
    pub(crate) fn models(&self) -> Result<Vec<plugin_host::AiModel>, ServiceError> {
        let listed = self.listed_models()?;
        Ok(listed.into_iter().map(models::Listed::model).collect())
    }

    /// The levels of reasoning each of [`Self::models`] takes, without
    /// those that take none.
    pub(crate) fn levels(&self) -> Result<Vec<plugin_host::AiModelLevels>, ServiceError> {
        let listed = self.listed_models()?;
        Ok(listed
            .into_iter()
            .filter_map(models::Listed::levels)
            .collect())
    }

    fn listed_models(&self) -> Result<Vec<models::Listed>, ServiceError> {
        let store = self
            .store()
            .map_err(|error| ServiceError::Failed(error.message))?;
        let providers: Vec<AiProviderConfig> = store
            .list_providers()
            .map_err(service_error)?
            .into_iter()
            .filter(|provider| provider.enabled)
            .collect();
        let discovered = self.all_discovered_models();
        Ok(models::models_with_discovered(
            &self.model_list(),
            &providers,
            &discovered,
            &self.used_models(),
            self.system.now(),
        ))
    }

    fn chats(&self) -> Result<Vec<AiChat>, ServiceError> {
        let engine = self.engine()?;
        let mut seen = std::collections::HashSet::new();
        Ok(engine
            .list_chats()
            .map_err(service_error)?
            .into_iter()
            // Two files with one ID, as after a copy in another app, list
            // as one chat.
            .filter(|chat| seen.insert(chat.id.clone()))
            .map(public_chat)
            .collect())
    }

    /// The chat `id` and its messages. Unless a run of this session works
    /// in the chat, a message a crash or a quit left in progress is
    /// written as interrupted first, or as completed for a tool call whose
    /// result the chat holds.
    fn read_chat(&self, id: &str) -> Result<(AiChat, Vec<AiMessage>), ServiceError> {
        Ok(match self.read_messages(id)? {
            Some(read) => (
                public_chat(read.chat.clone()),
                read.messages.iter().cloned().map(public_message).collect(),
            ),
            None => (new_chat(id), Vec::new()),
        })
    }

    /// The chat `id` and its messages, or none for a new chat whose files
    /// Noura hasn't written yet. The rest of the redraw shares this read.
    fn read_messages(&self, id: &str) -> Result<Option<Arc<ChatRead>>, ServiceError> {
        let engine = self.engine()?;
        let live = {
            let state = lock(&self.state);
            if state.new_chats.contains(id) {
                return Ok(None);
            }
            state.runs.values().any(|run| run.chat == id && run.live())
                || state.recovering.contains(id)
        };
        let read = self.read_to_draw(&engine, || {
            // Another device's run still writes what's in progress.
            if live || self.works_elsewhere(&engine, id).is_some() {
                return engine.read_chat(id);
            }
            engine.recover_interrupted_chat(id).or_else(|error| {
                if matches!(
                    error.code.as_str(),
                    "chat_not_found" | "invalid_chat_id" | "identity_conflict"
                ) {
                    return Err(error);
                }
                // The chat still reads when its messages can't be written.
                tracing::warn!(code = %error.code, "a chat's interrupted messages stayed in progress");
                engine.read_chat(id)
            })
        });
        read.map(Some).map_err(|error| chat_error(error, id))
    }

    /// A new chat, whose files wait for its first message to go out, so
    /// a chat whose message you don't let go out leaves nothing behind.
    fn create_chat(&self) -> Result<AiChat, ServiceError> {
        self.engine()?;
        let id = local_core::new_object_id("chat");
        lock(&self.state).new_chats.insert(id.clone());
        Ok(new_chat(&id))
    }

    fn rename_chat(
        &self,
        id: &str,
        title: &str,
        expected_revision: &str,
    ) -> Result<AiChat, ServiceError> {
        let engine = self.engine()?;
        if lock(&self.state).new_chats.contains(id) {
            return Err(unwritten());
        }
        let writes = self.chat_writes(id);
        let _writing = lock(&writes);
        engine
            .rename_chat(RenameChatInput {
                chat_id: id.to_owned(),
                title: title.to_owned(),
                expected_chat_revision: expected_revision.to_owned(),
            })
            .map(|written| public_chat(written.value))
            .map_err(|error| chat_write_error(error, id))
    }

    fn set_retention(
        &self,
        id: &str,
        retention: AiRetention,
        expected_revision: &str,
    ) -> Result<AiChat, ServiceError> {
        let engine = self.engine()?;
        if lock(&self.state).new_chats.contains(id) {
            return Err(unwritten());
        }
        let (retention, retention_days) = match retention {
            AiRetention::Permanent => (ChatRetention::Permanent, None),
            AiRetention::Ephemeral => (ChatRetention::Ephemeral, Some(EPHEMERAL_DAYS)),
        };
        let writes = self.chat_writes(id);
        let _writing = lock(&writes);
        engine
            .change_chat_retention(ChangeChatRetentionInput {
                chat_id: id.to_owned(),
                retention,
                retention_days,
                expected_chat_revision: expected_revision.to_owned(),
            })
            .map(|written| public_chat(written.value))
            .map_err(|error| chat_write_error(error, id))
    }

    /// Noura's core tools for plain chats: `read` (plus `list` and `search`
    /// on mobile), `write`, `edit`, and `ask`. Plugin tools are not injected.
    fn workspace_tools(&self) -> Result<Vec<AiToolDefinition>, ServiceError> {
        self.engine()?;
        let mut tools = notes::definitions();
        tools.extend(files::definitions());
        Ok(tools)
    }
}

/// Write the result `content` of the tool call `call` of the run `run` to
/// `chat`, then finish the call's message, `message`, with `status`.
#[expect(
    clippy::too_many_arguments,
    reason = "a tool result names the run, the chat, the call and its message, and how it ended"
)]
fn write_result(
    engine: &WorkspaceEngine,
    run: &str,
    chat: &str,
    call: &AiToolCall,
    message: Option<&str>,
    content: &str,
    status: ChatMessageStatus,
    error_code: Option<String>,
    epoch: u64,
) -> Result<(), CoreError> {
    let read = engine.read_chat(chat)?;
    engine.append_chat_tool_result(AppendChatToolResultInput {
        chat_id: chat.to_owned(),
        run_id: run.to_owned(),
        tool_call_id: call.id.clone(),
        tool_name: call.name.clone(),
        content: content.to_owned(),
        epoch: Some(epoch),
        expected_chat_revision: read.chat.revision,
    })?;
    let Some(message) = message else {
        return Ok(());
    };
    let read = engine.read_chat(chat)?;
    if let Some(current) = read.messages.iter().find(|known| known.id == message)
        && current.status == ChatMessageStatus::InProgress
    {
        engine.finish_chat_tool_call(FinishChatToolCallInput {
            chat_id: chat.to_owned(),
            message_id: message.to_owned(),
            content: call.arguments.clone(),
            status,
            error_code,
            expected_chat_revision: read.chat.revision,
            expected_message_revision: current.revision.clone(),
        })?;
    }
    Ok(())
}

/// The chat `id` that `create-chat` started, before its first file.
fn new_chat(id: &str) -> AiChat {
    AiChat {
        id: id.to_owned(),
        title: NEW_CHAT_TITLE.to_owned(),
        updated: local_core::now_rfc3339(),
        revision: String::new(),
        retention: AiRetention::Permanent,
        orb: None,
    }
}

fn public_chat(chat: Chat) -> AiChat {
    AiChat {
        id: chat.id,
        title: chat.title,
        updated: chat.updated,
        revision: chat.revision,
        retention: match chat.retention {
            ChatRetention::Permanent => AiRetention::Permanent,
            ChatRetention::Ephemeral => AiRetention::Ephemeral,
        },
        orb: chat.orb_id,
    }
}

/// An answer as it streams in, and the message it goes to.
struct Answer {
    chat: String,
    message: String,
    /// The message's revision as Noura began it.
    begun: String,
    /// The provider and model that write it.
    provider: String,
    model: String,
    /// How hard the model reasons, or none for its own default.
    effort: Option<workspace_format::orb::Effort>,
    text: String,
    calls: Vec<AiToolCall>,
    /// The lease epoch this answer and its calls are written under.
    epoch: u64,
}

/// What a provider's answer brings as it streams.
enum Heard<'a> {
    /// More of what the model thinks, in words to read.
    Thought(&'a str),
    Text(&'a str),
    Call(AiToolCall),
}

/// How a provider's answer ended.
enum Ended {
    Completed,
    Cancelled,
    /// A plugin the run relied on was turned off.
    Interrupted,
    Failed(Box<CoreError>),
}

/// What one plugin reaches through the host AI interface.
struct Access {
    ai: Arc<Ai>,
    plugin: String,
}

impl AiChats for Access {
    /// A phone's Orbs run on a computer, with that computer's providers. So
    /// with none connected on the phone, Orbs reads that yours aren't here,
    /// and not that an Orb needs one.
    fn providers(&self) -> Result<Vec<AiProvider>, ServiceError> {
        let providers = self.ai.providers()?;
        if providers.is_empty()
            && self.plugin == orbs::ORBS_PLUGIN
            && self.ai.executor_role() == ExecutorRole::ClientOnly
        {
            return Err(ServiceError::NotFound("provider".to_owned()));
        }
        Ok(providers)
    }

    fn models(&self) -> Result<Vec<plugin_host::AiModel>, ServiceError> {
        self.ai.models()
    }

    fn levels(&self) -> Result<Vec<plugin_host::AiModelLevels>, ServiceError> {
        self.ai.levels()
    }

    fn chats(&self) -> Result<Vec<AiChat>, ServiceError> {
        self.ai.chats()
    }

    fn read_chat(&self, id: &str) -> Result<(AiChat, Vec<AiMessage>), ServiceError> {
        self.ai.read_chat(id)
    }

    fn create_chat(&self) -> Result<AiChat, ServiceError> {
        self.ai.create_chat()
    }

    fn rename_chat(
        &self,
        id: &str,
        title: &str,
        expected_revision: &str,
    ) -> Result<AiChat, ServiceError> {
        self.ai.rename_chat(id, title, expected_revision)
    }

    fn set_retention(
        &self,
        id: &str,
        retention: AiRetention,
        expected_revision: &str,
    ) -> Result<AiChat, ServiceError> {
        self.ai.set_retention(id, retention, expected_revision)
    }

    fn workspace_tools(&self) -> Result<Vec<AiToolDefinition>, ServiceError> {
        self.ai.workspace_tools()
    }

    fn send(&self, request: AiRequest) -> Result<AiRun, ServiceError> {
        self.started("send");
        self.ai.send_with_files(&self.plugin, request)
    }

    fn send_along(&self, request: AiRequest) -> Result<AiRun, ServiceError> {
        self.started("send-along");
        self.ai.send_along_with_files(&self.plugin, request)
    }

    fn pending_messages(&self, chat: &str) -> Result<Vec<String>, ServiceError> {
        self.ai.pending_messages(chat)
    }

    fn answer_tools(
        &self,
        run: &str,
        results: Vec<AiToolResult>,
        tools: Vec<AiToolDefinition>,
    ) -> Result<AiRun, ServiceError> {
        self.started("answer-tools");
        self.own(run)?;
        let _ = (results, tools);
        self.ai.answer_tools(run)
    }

    fn run_tools(&self, run: &str) -> Result<AiRun, ServiceError> {
        self.started("run-tools");
        self.own(run)?;
        self.ai.run_tools(run)
    }

    fn resume(
        &self,
        chat: &str,
        provider: &str,
        tools: Vec<AiToolDefinition>,
    ) -> Result<AiRun, ServiceError> {
        self.started("resume");
        self.ai.resume(&self.plugin, chat, provider, tools)
    }

    fn read_run(&self, id: &str) -> Result<AiRun, ServiceError> {
        self.own(id)?;
        self.ai.read_run(id)
    }

    fn stop(&self, id: &str) -> Result<(), ServiceError> {
        self.own(id)?;
        self.ai.stop(id)
    }

    fn web_ready(&self) -> Result<bool, ServiceError> {
        Ok(self.ai.web_ready())
    }

    fn web_search(
        &self,
        query: &str,
        max_results: Option<u32>,
    ) -> Result<Vec<plugin_host::AiWebResult>, AiFailure> {
        self.started("web-search");
        self.ai
            .web_search(&self.plugin, query, max_results)
            .map_err(|failure| self.worded(failure))
    }

    fn web_fetch(&self, url: &str) -> Result<plugin_host::AiWebPage, AiFailure> {
        self.started("web-fetch");
        self.ai
            .web_fetch(&self.plugin, url)
            .map_err(|failure| self.worded(failure))
    }

    fn complete(
        &self,
        request: plugin_host::AiCompletionRequest,
    ) -> Result<plugin_host::AiCompletion, AiFailure> {
        self.started("complete");
        self.ai
            .complete(request)
            .map_err(|failure| self.worded(failure))
    }

    fn orbs(&self) -> Result<Vec<plugin_host::AiOrb>, ServiceError> {
        self.ai.orbs()
    }

    fn create_orb(&self, title: &str) -> Result<plugin_host::AiOrb, ServiceError> {
        self.ai.create_orb(title)
    }

    fn read_orb(
        &self,
        id: &str,
    ) -> Result<(plugin_host::AiOrb, Option<AiChat>, Vec<AiMessage>), ServiceError> {
        self.ai.read_orb(id)
    }

    fn orb_runs(&self, id: &str, limit: u32) -> Result<Vec<plugin_host::AiOrbRun>, ServiceError> {
        self.ai.orb_runs(id, limit)
    }

    fn chat_runs(&self, chat: &str) -> Result<Vec<plugin_host::AiChatRun>, ServiceError> {
        self.ai.chat_runs(chat)
    }

    fn undo_run(&self, run: &str) -> Result<plugin_host::AiChatRun, ServiceError> {
        self.started("undo-run");
        self.ai.undo_run(run)
    }

    fn send_to_orb(&self, id: &str, message: &str) -> Result<AiRun, ServiceError> {
        self.started("send-to-orb");
        self.ai.send_to_orb_with_files(&self.plugin, id, message)
    }

    fn run_orb(&self, id: &str) -> Result<AiRun, ServiceError> {
        self.started("run-orb");
        self.ai.run_orb(&self.plugin, id)
    }

    fn update_orb(
        &self,
        id: &str,
        changes: plugin_host::AiOrbChanges,
        expected_revision: &str,
    ) -> Result<plugin_host::AiOrb, ServiceError> {
        self.ai.update_orb(
            id,
            changes,
            expected_revision,
            &orbs::Editor::Plugin(self.plugin.clone()),
        )
    }

    fn orb_level(&self, id: &str) -> Result<Option<plugin_host::AiEffortLevel>, ServiceError> {
        self.ai.orb_level(id)
    }

    fn set_orb_level(
        &self,
        id: &str,
        level: Option<plugin_host::AiEffortLevel>,
        expected_revision: &str,
    ) -> Result<plugin_host::AiOrb, ServiceError> {
        self.ai.set_orb_level(id, level, expected_revision)
    }

    fn set_orb_paused(
        &self,
        id: &str,
        paused: bool,
        expected_revision: &str,
    ) -> Result<plugin_host::AiOrb, ServiceError> {
        self.ai.set_orb_paused(id, paused, expected_revision)
    }

    fn delete_orb(&self, id: &str, expected_revision: &str) -> Result<(), ServiceError> {
        self.ai.delete_orb(id, expected_revision)
    }

    fn orbs_held(&self) -> Result<bool, ServiceError> {
        Ok(self.ai.orbs_held())
    }

    fn keep_orbs_running(&self, keep: bool) -> Result<(), ServiceError> {
        self.ai.keep_orbs_running(keep)
    }

    fn review_orb(&self, id: &str) -> Result<(), ServiceError> {
        self.ai.review_orb(id)
    }

    fn home(&self) -> Result<plugin_host::AiOrbsHome, ServiceError> {
        self.ai
            .orbs_home()
            .map(|home| home::public_home(home, self.ai.system.platform(), self.ai.lang()))
    }

    fn start_run(&self, orb: &str, message: &str, place: &str) -> Result<AiRun, ServiceError> {
        self.started("start-run");
        self.ai
            .start_run_with_files(&self.plugin, orb, message, place)
    }

    fn attach_to(&self, composer: &str, to: &str) -> Result<(), ServiceError> {
        self.ai.attach_to(&self.plugin, composer, to);
        Ok(())
    }

    fn attachments(&self, to: &str) -> Result<Vec<plugin_host::AiAttachment>, ServiceError> {
        let attached = self.ai.attached(&self.plugin, to)?;
        Ok(attached.into_iter().map(attachments::public).collect())
    }

    fn sign_in_with_chatgpt(&self) -> Result<(), ServiceError> {
        self.ai.sign_in_with_chatgpt();
        Ok(())
    }

    fn read_run_view(&self, run: &str) -> Result<plugin_host::AiRunView, ServiceError> {
        self.ai.read_run_view(run)
    }

    fn chat_flow(
        &self,
        chat: &str,
        locale: &str,
    ) -> Result<Vec<plugin_host::AiFlowItem>, ServiceError> {
        self.ai.chat_flow(chat, locale)
    }

    fn suggestions(&self) -> Result<Vec<plugin_host::AiSuggestion>, ServiceError> {
        Ok(self.ai.suggestion_list().0)
    }

    fn suggestions_due(&self) -> Result<(), ServiceError> {
        #[cfg(feature = "test-hooks")]
        if !self
            .ai
            .suggestions_auto
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Ok(());
        }
        self.ai.suggestions_due();
        Ok(())
    }

    fn start_suggestion(&self, id: &str) -> Result<AiRun, ServiceError> {
        self.ai.start_suggestion(id)
    }

    fn hide_suggestion(&self, id: &str) -> Result<(), ServiceError> {
        self.ai.hide_suggestion(id)
    }

    fn create_orb_from_request(
        &self,
        request: &str,
        schedule: &str,
    ) -> Result<plugin_host::AiOrb, ServiceError> {
        self.ai.create_orb_from_request(request, schedule)
    }

    fn tool_ask(&self, name: &str, arguments: &str) -> Result<String, ServiceError> {
        self.ai.tool_ask(name, arguments)
    }

    fn tool_step(
        &self,
        name: &str,
        arguments: &str,
        output: Option<&str>,
        done: bool,
    ) -> Result<String, ServiceError> {
        self.ai.tool_step(name, arguments, output, done)
    }
}

impl Access {
    /// `failure` in the display language.
    fn worded(&self, mut failure: AiFailure) -> AiFailure {
        failure.message = self.ai.lang().message(&failure.message).into_owned();
        failure
    }

    /// Note, for tests, that the plugin made the `ai` call `name`, which
    /// starts work.
    fn started(&self, name: &str) {
        #[cfg(feature = "test-hooks")]
        lock(&self.ai.hooks)
            .starts
            .entry(self.plugin.clone())
            .or_default()
            .push(name.to_owned());
        #[cfg(not(feature = "test-hooks"))]
        let _ = name;
    }

    /// Refuse the run `id` unless this plugin sent it: another plugin's
    /// run is not found, though its ID is in the chat's files. Every
    /// plugin that holds `ai` reaches Orbs' runs, which their triggers
    /// start as often as you do.
    fn own(&self, id: &str) -> Result<(), ServiceError> {
        let state = lock(&self.ai.state);
        match state.runs.get(id) {
            Some(run) if run.plugin == self.plugin || run.orb.is_some() => Ok(()),
            Some(_) => Err(ServiceError::NotFound(id.to_owned())),
            None => {
                drop(state);
                self.ai.own_elsewhere(&self.plugin, id)
            }
        }
    }
}

/// Finish the assistant message `answer` began with its text, `status`
/// and `error_code`, and return the ID of the message that holds the
/// answer. A change to the chat made elsewhere meanwhile stays: the write
/// reads the chat again and tries once more. A change to the message
/// itself, as when another app edited or finished it, stays too, and the
/// answer goes to a new message after it.
fn finish_answer(
    engine: &WorkspaceEngine,
    run: &str,
    answer: &Answer,
    status: ChatMessageStatus,
    error_code: Option<&str>,
) -> Result<String, CoreError> {
    let mut attempts = 0;
    loop {
        attempts += 1;
        let read = engine.read_chat(&answer.chat)?;
        // The index may not list the message yet, as after it failed to
        // record it: the file then still holds what Noura wrote, or the
        // write finds that it doesn't.
        let changed = read
            .messages
            .iter()
            .any(|known| known.id == answer.message && known.revision != answer.begun);
        if changed {
            return answer_again(engine, run, answer, &read.chat.revision, status, error_code);
        }
        let finished = engine.finish_chat_assistant(FinishChatAssistantInput {
            chat_id: answer.chat.clone(),
            message_id: answer.message.clone(),
            content: answer.text.clone(),
            status: status.clone(),
            error_code: error_code.map(str::to_owned),
            expected_chat_revision: read.chat.revision.clone(),
            expected_message_revision: answer.begun.clone(),
        });
        match finished {
            Ok(_) => return Ok(answer.message.clone()),
            // The chat changed, or the message did after the read.
            Err(error)
                if matches!(
                    error.code.as_str(),
                    "revision_conflict" | "chat_message_not_in_progress"
                ) && attempts < 3 => {}
            Err(error) => return Err(error),
        }
    }
}

/// Write `answer` as a new assistant message of its chat, since the one
/// Noura began changed elsewhere. Returns the new message's ID.
fn answer_again(
    engine: &WorkspaceEngine,
    run: &str,
    answer: &Answer,
    chat_revision: &str,
    status: ChatMessageStatus,
    error_code: Option<&str>,
) -> Result<String, CoreError> {
    tracing::warn!("an answer's message changed elsewhere, so the answer went to a new message");
    let begun = engine.begin_chat_assistant(BeginChatAssistantInput {
        chat_id: answer.chat.clone(),
        run_id: run.to_owned(),
        provider_id: answer.provider.clone(),
        model_id: answer.model.clone(),
        epoch: Some(answer.epoch),
        expected_chat_revision: chat_revision.to_owned(),
    })?;
    engine.finish_chat_assistant(FinishChatAssistantInput {
        chat_id: answer.chat.clone(),
        message_id: begun.value.id.clone(),
        content: answer.text.clone(),
        status,
        error_code: error_code.map(str::to_owned),
        expected_chat_revision: begun.chat_revision.clone().unwrap_or_default(),
        expected_message_revision: begun.revision.clone(),
    })?;
    Ok(begun.value.id)
}

/// A chat's title from the first line of its first message, which also
/// titles a run your message starts. A link reads as its label or its
/// file's name.
pub(crate) fn chat_title(message: &str) -> String {
    let message = mentions::without_links(message);
    let line = message.trim().lines().next().unwrap_or_default();
    let title = copy::short_title(line, TITLE_CHARS);
    if title.is_empty() {
        NEW_CHAT_TITLE.to_owned()
    } else {
        title
    }
}

/// A new provider's ID, from its name, unused among `existing`.
fn new_provider_id(name: &str, existing: &[AiProviderConfig]) -> String {
    let base: String = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base = if base.is_empty() {
        "provider".to_owned()
    } else {
        base.chars().take(48).collect()
    };
    let taken = |id: &str| existing.iter().any(|provider| provider.id == id);
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|number| format!("{base}-{number}"))
        .find(|id| !taken(id))
        .unwrap_or(base)
}

/// The tools a plugin offers with a request, checked: unique names and a
/// JSON Schema for each.
fn check_tools(tools: &[AiToolDefinition]) -> Result<(), ServiceError> {
    let mut names = std::collections::HashSet::new();
    for tool in tools {
        let valid_name = !tool.name.is_empty()
            && tool.name.len() <= 64
            && tool.name.chars().all(|character| {
                character.is_ascii_lowercase()
                    || character.is_ascii_digit()
                    || matches!(character, '-' | '_')
            });
        if !valid_name || !names.insert(tool.name.as_str()) {
            return Err(ServiceError::Failed(format!(
                "The tool name \u{201c}{}\u{201d} isn't valid or repeats.",
                tool.name
            )));
        }
        match serde_json::from_str::<serde_json::Value>(&tool.input_schema) {
            Ok(schema) if schema.is_object() || schema.is_boolean() => {}
            _ => {
                return Err(ServiceError::Failed(format!(
                    "The input schema of the tool {} isn't a JSON Schema.",
                    tool.name
                )));
            }
        }
    }
    Ok(())
}

fn public_message(message: ChatMessage) -> AiMessage {
    AiMessage {
        id: message.id,
        kind: match message.kind {
            ChatMessageKind::User => AiMessageKind::User,
            ChatMessageKind::Assistant => AiMessageKind::Assistant,
            ChatMessageKind::ToolCall => AiMessageKind::ToolCall,
            ChatMessageKind::ToolResult => AiMessageKind::ToolResult,
            ChatMessageKind::ContextSummary => AiMessageKind::ContextSummary,
        },
        status: match message.status {
            ChatMessageStatus::InProgress => AiMessageStatus::InProgress,
            ChatMessageStatus::Completed => AiMessageStatus::Completed,
            ChatMessageStatus::Interrupted => AiMessageStatus::Interrupted,
            ChatMessageStatus::Cancelled => AiMessageStatus::Cancelled,
            ChatMessageStatus::Failed => AiMessageStatus::Failed,
        },
        content: message.content,
        provider: message.provider_id,
        model: message.model_id,
        error_code: message.error_code,
        created: message.created,
        tool_name: message.tool_name,
    }
}

/// A failure as a plugin sees it: a code, and a message written for
/// people. Neither ever holds a provider's own words, headers or a key.
fn failure_of(error: &CoreError) -> AiFailure {
    let message = match error.code.as_str() {
        "provider_not_found" => "The provider isn't set up or turned on anymore.",
        "credential_store_error" => "Couldn't read the provider's key from the credential store.",
        "endpoint_insecure" => "Use HTTPS, or HTTP only for a server on this computer.",
        "revision_conflict" => "The chat changed elsewhere, so the answer wasn't saved.",
        "provider_stream_incomplete" => "The provider stopped early. Try again.",
        "provider_auth_failed" => {
            "The provider didn't accept the key. Update it in Settings > Plugins."
        }
        "provider_key_missing" => "The provider has no key yet. Add one in Settings > Plugins.",
        "provider_billing" => "The provider account is out of credit. Check its billing.",
        "provider_rate_limited" => "The provider is limiting requests. Try again in a minute.",
        "provider_model_not_found" | "provider_model_retired" => {
            "The provider doesn't offer this model anymore. Pick another one."
        }
        "provider_model_off" => "The provider account can't use this model. Pick another one.",
        "provider_too_long" => "This chat is too long for the model. Start a new chat.",
        "provider_overloaded" => "The provider is down or busy. Try again in a few minutes.",
        "provider_unreachable" => "Noura couldn't reach the provider. Check your connection.",
        "provider_not_running" => {
            "The program that runs the model isn't running on this computer. Start it, then try again."
        }
        "provider_connection_lost" => "The connection to the provider dropped. Try again.",
        "provider_plan_limit" => "The ChatGPT plan has no usage left for Noura.",
        "provider_signed_out" => {
            "Noura is signed out of ChatGPT. Sign in again in Settings > Plugins."
        }
        PLUGIN_DISABLED => "You turned off a plugin this answer relied on.",
        run::machine::INTERRUPTED => "Noura stopped before this answer finished.",
        _ => match error.category {
            local_core::ErrorCategory::Provider | local_core::ErrorCategory::Transient => {
                "The provider couldn't answer. Send a message to continue."
            }
            local_core::ErrorCategory::Filesystem | local_core::ErrorCategory::Permission => {
                "Noura couldn't write to this chat's files."
            }
            _ => "Noura couldn't finish this answer.",
        },
    };
    AiFailure {
        code: error_code(error),
        message: message.to_owned(),
    }
}

/// The code of `error` as a chat message records it: ASCII letters,
/// digits, dots, hyphens and underscores, up to 128 bytes.
fn error_code(error: &CoreError) -> String {
    let code = error.code.as_str();
    let valid = !code.is_empty()
        && code.len() <= 128
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'));
    if valid {
        code.to_owned()
    } else {
        "ai_request_failed".to_owned()
    }
}

/// An error from a chat read, for the plugin: a chat Noura can't find is
/// `NotFound`.
fn chat_error(error: CoreError, id: &str) -> ServiceError {
    match error.code.as_str() {
        "chat_not_found" | "invalid_chat_id" => ServiceError::NotFound(id.to_owned()),
        "identity_conflict" => ServiceError::IdentityConflict(id.to_owned()),
        _ => service_error(error),
    }
}

/// An error from a write to the chat `id`'s own file, for the plugin: the
/// file no longer holding the revision the write carried is a
/// `RevisionConflict`, and nothing was written.
fn chat_write_error(error: CoreError, id: &str) -> ServiceError {
    match error.code.as_str() {
        "revision_conflict" => ServiceError::RevisionConflict(id.to_owned()),
        "chat_title_required" => ServiceError::Failed("Give the chat a name.".to_owned()),
        _ => chat_error(error, id),
    }
}

/// The approval sheet for the call the run `run` waits on, if one does. Of
/// several, it's the one whose question came first.
fn prompt_of(run: &Run, lang: crate::i18n::Lang) -> Option<AiToolPrompt> {
    prompt_for(run, run.asking.as_ref()?, lang)
}

/// The approval sheet for the call `call` of the run `run`, while it waits
/// for your answer.
fn prompt_for(run: &Run, call: &str, lang: crate::i18n::Lang) -> Option<AiToolPrompt> {
    if !run.waits_on(call) {
        return None;
    }
    let ask = run.ask_of(call)?;
    // An approval a running call asked from inside shows that call.
    let model_call = ask.inside.as_deref().unwrap_or(call);
    let inside = run.inside_asks.get(call);
    let command = inside
        .and_then(|inside| inside.caller.as_ref())
        .and_then(|caller| caller.command());
    let target = inside
        .and_then(|inside| inside.target.as_ref())
        .or_else(|| command.map(|(_, target)| target))
        .or_else(|| run.targets.get(model_call))?;
    let asked = command
        .map(|(call, _)| call)
        .or_else(|| run.tool_calls.iter().find(|known| known.id == model_call))?;
    let asked = plugin_tools::inner(target, asked);
    let schema = if target.plugin == plugin_host::KERNEL_PLUGIN_ID {
        run.tools
            .iter()
            .find(|tool| tool.name == asked.name)
            .map(|tool| tool.input_schema.as_str())
            .unwrap_or("{}")
    } else {
        target.schema.as_str()
    };
    // A call to an MCP server's tool shows what that tool gets, whether a
    // command makes it or the model.
    let (arguments, schema, shown_as) = match (&ask.server_call, &ask.reason) {
        (Some((arguments, schema)), approvals::Reason::Server(call)) => (
            arguments.as_str(),
            schema.as_str(),
            // Never the server's ID: one called `tasks` would hide the
            // fields that a plugin of Noura's own by that name does.
            ("mcp", call.tool.as_str()),
        ),
        // So does a call to a plugin's tool that a command makes.
        (Some((arguments, schema)), _) => (
            arguments.as_str(),
            schema.as_str(),
            (target.plugin.as_str(), target.tool.as_str()),
        ),
        _ => (
            asked.arguments.as_str(),
            schema,
            (target.plugin.as_str(), target.tool.as_str()),
        ),
    };
    let heading = tools::heading(&ask.action, shown_as.0, shown_as.1, arguments);
    Some(AiToolPrompt {
        run: run.id.clone(),
        chat: run.chat.clone(),
        call: call.to_owned(),
        title: ask.action.clone(),
        heading: heading.clone(),
        orb: ask.orb_title.clone(),
        run_title: ask.run_title.clone(),
        tool: target.tool.clone(),
        plugin_id: target.plugin.clone(),
        plugin_name: target.plugin_name.clone(),
        fields: tools::fields(arguments, schema),
        input: tools::indented(arguments),
        scopes: ask.scopes.clone(),
        since: ask.since,
        asked: ask.asked.clone(),
        avatar: match &run.orb {
            Some(job) => tools::orb_avatar(
                &job.orb_id,
                &job.title,
                job.avatar.as_deref(),
                job.color.as_deref(),
            ),
            None => tools::orb_avatar(
                workspace_format::orb::DEFAULT_ORB_ID,
                orbs::DEFAULT_ORB_TITLE,
                None,
                None,
            ),
        },
        details: {
            let mut details =
                tools::details(&ask.reason, shown_as, arguments, schema, &heading, lang);
            if target.tool == "browser_upload"
                && let Some(outgoing) = &ask.outgoing
            {
                details.push(crate::AiToolDetail::Text(outgoing.clone()));
            }
            if let Some(text) = &ask.text {
                details =
                    tools::marked_details(details, &text.private, &text.trusted, &text.untrusted);
            }
            details.extend(ask.notes.iter().cloned().map(crate::AiToolDetail::Sentence));
            details
        },
        always: approvals::widens(&ask.reason)
            .filter(|_| ask.scopes.contains(&approvals::ApprovalScope::Always))
            .map(|(_, entry)| entry),
    })
}

/// A plugin-facing error's message, for you.
fn service_message(error: &ServiceError) -> String {
    match error {
        ServiceError::Failed(message) => message.clone(),
        _ => "Noura couldn't save the approval.".to_owned(),
    }
}

fn service_error(error: CoreError) -> ServiceError {
    tracing::warn!(code = %error.code, operation = %error.operation, "an AI call failed");
    match error.code.as_str() {
        "revision_conflict" => ServiceError::Failed(
            "The chat changed elsewhere. Showing the latest version.".to_owned(),
        ),
        "file_not_downloaded" => {
            ServiceError::Failed("This chat isn't downloaded yet. Try again once it is.".to_owned())
        }
        _ => ServiceError::Failed(error.message),
    }
}

fn settings_error(error: CoreError) -> AppError {
    tracing::warn!(code = %error.code, "an AI setting wasn't saved");
    let message = match error.code.as_str() {
        "provider_invalid" => "Give the provider a model.".to_owned(),
        "provider_kind_invalid" => "Choose one of the kinds Noura offers.".to_owned(),
        "credential_store_error" => "Couldn't reach the credential store.".to_owned(),
        "credential_empty" => "Enter the key.".to_owned(),
        "provider_not_found" => "Turn the provider on first.".to_owned(),
        _ => error.message,
    };
    AppError::new(&error.code, message)
}

/// No run takes tool results from a plugin: Noura runs every run's calls,
/// a plain chat's as the default Orb's.
fn own_calls() -> ServiceError {
    ServiceError::Failed("Noura runs an Orb's tool calls itself.".to_owned())
}

fn unwritten() -> ServiceError {
    ServiceError::Failed("Send a first message to save this chat.".to_owned())
}

fn no_workspace_core() -> CoreError {
    CoreError::new(
        "workspace_not_open",
        local_core::ErrorCategory::Validation,
        "No workspace is open",
        "ai_run",
    )
}

fn provider_missing() -> CoreError {
    CoreError::validation(
        "provider_not_found",
        "The enabled AI provider does not exist",
        "ai_run",
    )
}

fn plugin_disabled() -> CoreError {
    CoreError::validation(
        PLUGIN_DISABLED,
        "A plugin the AI run relied on was turned off",
        "ai_run",
    )
}

/// The code of a run that went before its request left, as after a switch
/// to another workspace.
const CANCELLED: &str = "ai_run_cancelled";

fn cancelled() -> CoreError {
    CoreError::new(
        CANCELLED,
        local_core::ErrorCategory::Transient,
        "The AI run ended before its request left",
        "ai_run",
    )
}

/// Whether the last message of `chat` that doesn't wait is a whole answer.
fn is_answered(engine: &WorkspaceEngine, chat: &str) -> Result<bool, CoreError> {
    let messages = engine.read_chat(chat)?.messages;
    let last = messages.iter().rfind(|message| !message.pending());
    Ok(last.is_some_and(|last| {
        last.kind == ChatMessageKind::Assistant && last.status == ChatMessageStatus::Completed
    }))
}

fn incomplete() -> CoreError {
    CoreError::new(
        "provider_stream_incomplete",
        local_core::ErrorCategory::Transient,
        "The AI provider stream ended without a terminal response",
        "ai_run",
    )
}

fn uuid_v4() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The kinds of provider Noura offers, each with the name Settings shows.
#[cfg(feature = "test-hooks")]
pub(crate) fn provider_kinds() -> &'static [(&'static str, &'static str)] {
    &local_core::AI_PROVIDER_KINDS
}

/// One provider Settings lists to connect with a key: an entry of
/// [`ai_provider_catalog`], with what you saved of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiProviderChoice {
    /// The catalog ID, such as `neuralwatt`, that
    /// [`App::connect_ai_provider`](crate::App::connect_ai_provider)
    /// takes.
    pub id: &'static str,
    /// The provider client requests go through, such as `openai`.
    pub kind: &'static str,
    /// The name Settings shows, such as `Neuralwatt`.
    pub name: &'static str,
    /// The model a new connection's chats use.
    pub default_model: &'static str,
    /// The base address requests go to, or `None` for the client's own.
    pub endpoint: Option<&'static str>,
    /// The default model's context window in tokens, when known.
    pub context_window: Option<u32>,
    /// Whether Settings lists it first: the providers Noura connects to
    /// natively.
    pub featured: bool,
    /// The provider you set up with this kind and address, if there is
    /// one.
    pub provider: Option<String>,
    /// Whether that provider's key is in the credential store.
    pub connected: bool,
    /// What's wrong with that key, when something is.
    pub key_state: Option<local_core::AiKeyState>,
    /// Whether its chats' web searches go to it, and not to the keyless
    /// search services.
    pub searches_itself: bool,
}

/// Each provider in the catalog, sorted by name, with what `rows` holds of
/// it: the first provider of its kind at its address. A row that matches
/// no entry, such as an Ollama server, belongs to none.
pub(crate) fn provider_choices(rows: &[AiProviderRow]) -> Vec<AiProviderChoice> {
    ai_provider_catalog()
        .iter()
        .map(|entry| {
            let endpoint = entry.endpoint.as_deref();
            let row = rows
                .iter()
                .find(|row| row.kind == entry.kind && row.endpoint.as_deref() == endpoint);
            AiProviderChoice {
                id: &entry.id,
                kind: &entry.kind,
                name: &entry.name,
                default_model: &entry.model,
                endpoint,
                context_window: entry.context_window,
                featured: entry.featured,
                provider: row.map(|row| row.id.clone()),
                connected: row.is_some_and(|row| row.has_key),
                key_state: row.and_then(|row| row.key_state),
                searches_itself: local_core::NativeSearchApi::for_provider(&entry.kind, endpoint)
                    .is_some(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_message_names_its_chat_from_its_first_line() {
        assert_eq!(
            chat_title("  Plan the garden\nwith tomatoes"),
            "Plan the garden"
        );
        assert_eq!(chat_title("\n\n"), NEW_CHAT_TITLE);
        assert_eq!(chat_title(&"a".repeat(100)).chars().count(), TITLE_CHARS);
        assert_eq!(chat_title("Tabs\tgo"), "Tabs go");
        for (message, title) in [
            (
                "Compare [[Garden]] with [[Notes/Yard|the yard]]",
                "Compare Garden with the yard",
            ),
            ("Read [[Papers/soil.pdf#page=2]]", "Read soil.pdf"),
            ("What is ![[Photos/leaf.jpg]] this?", "What is this?"),
            ("![[leaf.jpg]]\nWhat is this?", "What is this?"),
            ("![[Photos/leaf.jpg]]\n![[root.jpg]]", "leaf.jpg"),
            ("Why does `[[Garden]]` stay?", "Why does `Garden` stay?"),
            ("![[Garden", "Garden"),
        ] {
            assert_eq!(chat_title(message), title, "{message}");
        }
        // A long line is cut between words, with an ellipsis.
        let long = "Compare the Italian number providers and draft the email to the board about \
                    pricing";
        let title = chat_title(long);
        assert_eq!(
            title,
            "Compare the Italian number providers and draft the email to the\u{2026}"
        );
        assert!(title.chars().count() <= TITLE_CHARS);
    }

    /// A run of `plugin` with `status`, in a service with no workspace.
    fn service_with(id: &str, plugin: &str, status: AiRunStatus) -> (Arc<Ai>, tempfile::TempDir) {
        let app_data = tempfile::tempdir().unwrap();
        let ai = Ai::new(app_data.path(), Arc::new(crate::NoSystem));
        let mut run = Run::new(
            id,
            plugin,
            "chat_01jbcdefghjkmnpqrstvwxyz0a",
            "local",
            true,
            Vec::new(),
        );
        run.status = status;
        lock(&ai.state).runs.insert(id.to_owned(), run);
        (ai, app_data)
    }

    /// Stop pressed after a run shows as streaming but before its stream
    /// started, as when you allow a provider and press Stop at once, stops
    /// the stream as soon as it starts.
    #[test]
    fn stop_before_the_stream_starts_stops_it_once_it_does() {
        let (ai, _app_data) = service_with("run_1", "ai", AiRunStatus::Streaming);

        ai.access("ai").stop("run_1").unwrap();

        assert!(ai.streaming("run_1", "operation_1"), "the stream stops");
        assert_eq!(
            lock(&ai.state).runs["run_1"].operation.as_deref(),
            Some("operation_1")
        );
        // A stop that came once stops one stream.
        assert!(!ai.streaming("run_1", "operation_2"));
    }

    #[test]
    fn a_plugin_reaches_only_its_own_runs() {
        let (ai, _app_data) = service_with("run_1", "ai", AiRunStatus::Streaming);
        let other = ai.access("other");

        assert_eq!(
            other.read_run("run_1"),
            Err(ServiceError::NotFound("run_1".to_owned()))
        );
        assert_eq!(
            other.stop("run_1"),
            Err(ServiceError::NotFound("run_1".to_owned()))
        );
        assert_eq!(
            other.answer_tools("run_1", Vec::new(), Vec::new()),
            Err(ServiceError::NotFound("run_1".to_owned()))
        );
        assert_eq!(
            other.run_tools("run_1"),
            Err(ServiceError::NotFound("run_1".to_owned()))
        );
        assert!(!lock(&ai.state).runs["run_1"].stop_requested);
        assert_eq!(ai.access("ai").read_run("run_1").unwrap().id, "run_1");
    }

    #[test]
    fn new_provider_ids_come_from_names_and_never_repeat() {
        let existing = |id: &str| AiProviderConfig {
            id: id.into(),
            kind: "openai".into(),
            display_name: id.into(),
            model: "m".into(),
            endpoint: None,
            credential_ref: None,
            enabled: true,
            context_window: None,
            shown_models: Vec::new(),
            hidden_models: Vec::new(),
            key_state: None,
        };
        assert_eq!(new_provider_id("My OpenAI", &[]), "my-openai");
        assert_eq!(
            new_provider_id("My OpenAI", &[existing("my-openai")]),
            "my-openai-2"
        );
        assert_eq!(new_provider_id("✨", &[]), "provider");
    }
}
