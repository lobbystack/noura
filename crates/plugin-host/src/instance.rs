//! One store of a running plugin: the capability interfaces linked into
//! it, the deadline and memory cap of each call, and calls into its
//! exports. [`crate::RunningPlugin`] starts a new store after a call fails.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use local_core::{CoreError, HostRequest, HostRequests, WebMethod};
use parking_lot::RwLock;
use wasmtime::component::types::ComponentItem;
use wasmtime::component::{Component, HasSelf, InstancePre, Linker, LinkerInstance, ResourceType};
use wasmtime::{Engine, Store, UpdateDeadline};

use crate::{
    AiChats, Capability, ClockReading, DeviceClock, DeviceLocale, Drawn, EntryKind, Limits, Listed,
    MAX_DOTS, MAX_LINES, MAX_NODES, MenuBarService, Navigation, NewObject, NotificationService,
    ObjectChanges, ObjectRead, ObjectRecord, ObjectTypes, PasteService, PluginConfig, PluginEvents,
    PropertyProblem, Reads, RecordingSignalsService, Router, SERVICE_WRITTEN_TYPES, ServiceError,
    ShortcutService, SpeechService, TypeError, WorkspaceObjects, WorkspacePath, WorkspaceReads,
    graph::check_picture,
    object_types::type_of_id,
    runtime::{EpochTicker, Failure, StoreLimiter, deadline_ticks},
};

mod bindings {
    wasmtime::component::bindgen!({
        path: "../plugin-sdk/wit",
        world: "plugin",
        additional_derives: [PartialEq, Eq],
    });
}

use bindings::Plugin;
pub use bindings::exports::noura::plugin::calendar_changes::EntryChange;
pub use bindings::exports::noura::plugin::commands::Command;
pub use bindings::exports::noura::plugin::inbox::Section as InboxSection;
pub use bindings::exports::noura::plugin::kernel_events::{
    KernelEvent, MicrophoneUse, NotificationChoice, RunOpening, ShortcutEvent,
};
pub use bindings::exports::noura::plugin::object_types::ObjectType;
pub use bindings::exports::noura::plugin::reminders::{Action as ReminderAction, Reminder};
pub use bindings::exports::noura::plugin::tools::{
    Effect as ToolEffect, Idempotency as ToolIdempotency, Tool,
};
pub use bindings::exports::noura::plugin::view::Page;
use bindings::exports::noura::plugin::{
    calendar_changes as calendar_changes_export, commands as commands_export,
    config_events as config_events_export, inbox as inbox_export, kernel_events as events_export,
    object_types as types_export, reminders as reminders_export, settings as settings_export,
    tools as tools_export, view as view_export,
};
pub use bindings::noura::plugin::ai::{
    Attachment as AiAttachment, AttachmentKind as AiAttachmentKind, ChangeKind as AiChangeKind,
    Chat as AiChat, ChatRun as AiChatRun, Completion as AiCompletion,
    CompletionRequest as AiCompletionRequest, Effort as AiEffort, EffortLevel as AiEffortLevel,
    Failure as AiFailure, FileChange as AiFileChange, FlowAnswer as AiFlowAnswer,
    FlowItem as AiFlowItem, FlowStep as AiFlowStep, FlowSteps as AiFlowSteps, Message as AiMessage,
    MessageKind as AiMessageKind, MessageStatus as AiMessageStatus, Model as AiModel,
    ModelLevels as AiModelLevels, Orb as AiOrb, OrbChanges as AiOrbChanges, OrbRun as AiOrbRun,
    OrbRunStatus as AiOrbRunStatus, OrbStart as AiOrbStart, OrbState as AiOrbState,
    OrbsHome as AiOrbsHome, Place as AiPlace, PlanItem as AiPlanItem, PlanState as AiPlanState,
    Provider as AiProvider, Request as AiRequest, Retention as AiRetention, Run as AiRun,
    RunAuthor as AiRunAuthor, RunMessage as AiRunMessage, RunRow as AiRunRow,
    RunStatus as AiRunStatus, RunStep as AiRunStep, RunView as AiRunView,
    ScheduleRow as AiScheduleRow, Source as AiSource, StepIcon as AiStepIcon,
    StepState as AiStepState, Suggestion as AiSuggestion, ThreadItem as AiThreadItem,
    ToolCall as AiToolCall, ToolDefinition as AiToolDefinition, ToolResult as AiToolResult,
    WebPage as AiWebPage, WebResult as AiWebResult,
};
pub use bindings::noura::plugin::buttons::Icon as ButtonIcon;
pub use bindings::noura::plugin::config::{ConfigError, Scope as ConfigScope};
pub use bindings::noura::plugin::controls::{ChipIcon, ItemIcon};
pub use bindings::noura::plugin::global_shortcuts::Shortcut as ShortcutState;
pub use bindings::noura::plugin::graph::{Dot, Kind as DotKind, Picture};
pub use bindings::noura::plugin::menu_bar::{Entry as MenuBarEntry, EntryKind as MenuBarEntryKind};
pub use bindings::noura::plugin::navigation::{Placement, SettingsSection};
pub use bindings::noura::plugin::notifications::{Action as NotificationAction, Notification};
pub use bindings::noura::plugin::paste::Method as PasteMethod;
pub use bindings::noura::plugin::recording_signals::{
    Outcome as RecordingOutcome, Position as SignalPosition, Signals as RecordingSignals,
};
pub use bindings::noura::plugin::speech::{
    Channel as SpeechChannel, Microphone as SpeechMicrophone, Model as SpeechModel,
    Preferences as SpeechPreferences, Recording, RecordingOptions, RecordingState,
    Segment as SpeechSegment, Source as SpeechSource,
};
pub(crate) use bindings::noura::plugin::types::Error as CallError;
pub use bindings::noura::plugin::ui::{
    Activity, ActivityState, Avatar, Calendar, CalendarEntry, CalendarMode, Check, Choice, Color,
    Column, ColumnPress, Composer, DatePicker, Editable, EditableStyle, EmptyState, Event, Field,
    Form, GroupedPicker, GroupedPickerOption, Heading, HeadingLevel, HostKind, Icon, Input, Item,
    ItemList, LinkRow, MenuItem, Message, MessageAuthor, Move, NameField, Naming, Node, NodeKind,
    Picker, PickerOption, PickerSection, Pill, Popover, Section, SidePanel, SortOrder,
    Status as ItemStatus, Submission, Table, Target, Value, VirtualList, VirtualRow,
};
use bindings::noura::plugin::{
    ai, buttons, clock, command_calls, config, controls, errors, events, global_shortcuts, graph,
    links, locale, menu_bar, navigation, network, notifications, objects, paste, recording_signals,
    speech, types, workspace,
};

/// The most characters of an error a plugin reports that Noura keeps.
const MAX_REPORT: usize = 500;

/// The capability behind object types, their panels and object writes.
const OBJECT_TYPES: &str = "object-types";

/// The capabilities a running plugin may use now. Revoking one changes
/// this, and the plugin's next call sees the change.
pub(crate) type Grants = Arc<RwLock<Vec<Capability>>>;

/// Why a call into a running plugin failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PluginError {
    /// The plugin doesn't hold the capability the call needs: its
    /// manifest doesn't declare it, or you revoked it. The host made no
    /// call.
    #[error("the plugin doesn't hold the {capability} capability")]
    CapabilityNotDeclared { capability: &'static str },
    #[error("the plugin failed to start: {0}")]
    Instantiate(String),
    /// The plugin uses something of Noura's plugin interface that this
    /// version doesn't have. It can't start here, however often it tries.
    #[error("the plugin needs a newer version of Noura: {0}")]
    NeedsNewerNoura(String),
    #[error("the plugin needs more than its {cap_bytes}-byte memory cap")]
    MemoryCap { cap_bytes: usize },
    /// The call ran past one of its time limits: the plugin's own work
    /// past [`Limits::call_deadline`], or the whole call, waits included,
    /// past [`Limits::max_call_time`]. `deadline` is the limit it passed.
    #[error("the plugin ran past its {deadline:?} deadline")]
    Deadline { deadline: Duration },
    #[error("the plugin failed: {0}")]
    Call(String),
    /// The plugin's code failed and said why with `errors.report`. The
    /// words are the plugin's own, so nothing vouches for them.
    #[error("the plugin failed: {0}")]
    Reported(String),
    /// Another call into the plugin was running and didn't finish in
    /// time, or the call came back into a plugin waiting for it.
    #[error("the plugin {plugin} is busy")]
    Busy { plugin: String },
    /// The plugin failed too often and stopped for this session.
    #[error("the plugin failed too often and stopped")]
    Stopped,
    /// The plugin's component doesn't export the interface the call needs.
    #[error("the plugin doesn't export {interface}")]
    NotExported { interface: &'static str },
}

impl PluginError {
    /// Whether the plugin itself failed: it trapped, ran past its deadline
    /// or outgrew its memory cap. The host then starts a new store for its
    /// next call, and counts the failure.
    pub fn is_failure(&self) -> bool {
        matches!(
            self,
            Self::Instantiate(_)
                | Self::NeedsNewerNoura(_)
                | Self::MemoryCap { .. }
                | Self::Deadline { .. }
                | Self::Call(_)
                | Self::Reported(_)
        )
    }
}

/// The services a plugin's capability interfaces call. The app provides
/// them; the host checks each call against the plugin's capabilities
/// first.
#[derive(Clone, Default)]
pub struct Services {
    /// Reads the open workspace, for `workspace-read`.
    pub workspace: Option<Arc<dyn WorkspaceReads>>,
    /// Writes objects of the plugin's own types, for `object-types`.
    pub objects: Option<Arc<dyn WorkspaceObjects>>,
    /// The object types the workspace's running plugins hold.
    pub types: ObjectTypes,
    /// The only types the plugin may register, or none for any. One that
    /// Noura's AI built registers the types it listed when it installed.
    pub only_types: Option<Vec<String>>,
    /// Sends requests through `local-core`'s web access boundary, for
    /// `network`.
    pub network: Option<Arc<HostRequests>>,
    /// Finds the plugins whose commands a plugin calls, for the targets of
    /// `commands`.
    pub router: Weak<Router>,
    /// The instant now and this device's time zone. Without one, plugins
    /// read this computer's clock and time zone.
    pub clock: Option<Arc<dyn DeviceClock>>,
    /// The active display locale tag. Without one, plugins receive `"en"`.
    pub locale: Option<Arc<dyn DeviceLocale>>,
    /// Opens objects and the plugin's pages in the window you acted in,
    /// for `views`. Without one, every request fails.
    pub navigation: Option<Arc<dyn Navigation>>,
    /// Whether the plugin opens only addresses on the hosts it may connect
    /// to, as one Noura's AI built does. Nobody read its code, and an
    /// address can carry text out of the workspace.
    pub opens_own_hosts_only: bool,
    /// Chats with the AI providers you set up, for `ai`. Without one,
    /// every call fails.
    pub ai: Option<Arc<dyn AiChats>>,
    /// Recording and speech-to-text, for `speech`. Without one, every
    /// call fails.
    pub speech: Option<Arc<dyn SpeechService>>,
    /// The indicator and sounds of recordings, for `recording-signals`.
    pub recording_signals: Option<Arc<dyn RecordingSignalsService>>,
    /// The plugin's global shortcuts, for `global-shortcuts`.
    pub shortcuts: Option<Arc<dyn ShortcutService>>,
    /// Pasting into the focused app, for `paste`.
    pub paste: Option<Arc<dyn PasteService>>,
    /// The plugin's menu bar entries, for `menu-bar-items`.
    pub menu_bar: Option<Arc<dyn MenuBarService>>,
    /// The plugin's notifications, for `notifications`.
    pub notifications: Option<Arc<dyn NotificationService>>,
    /// The plugin's events, which start Orbs' triggers, for `events`.
    pub events: Option<Arc<dyn PluginEvents>>,
    /// The plugin's own settings, for `config`, which needs no
    /// capability. Without one, every call fails.
    pub config: Option<Arc<dyn PluginConfig>>,
}

/// How long the current call has run, measured on the host's
/// suspension-resilient epoch clock.
#[derive(Clone, Copy)]
struct Clock {
    started: Duration,
    /// Time spent waiting for the network or another plugin, which the
    /// deadline doesn't count.
    waited: Duration,
    /// How long the plugin's own work may take.
    deadline: Duration,
    /// How long the whole call may take, waits included.
    max_time: Duration,
    /// The limit that interrupted the call, once one did.
    passed: Option<Duration>,
}

impl Clock {
    fn start(limits: Limits, now: Duration) -> Self {
        Self {
            started: now,
            waited: Duration::ZERO,
            deadline: limits.call_deadline,
            max_time: limits.max_call_time,
            passed: None,
        }
    }

    /// Where the call stands once `elapsed` has gone by since it started:
    /// the limit it passed, its own work's deadline first, or else the
    /// time its own work has left. It reads no clock, so the check and
    /// what's left come from one reading, however slowly the call runs.
    fn at(&self, elapsed: Duration) -> Result<Duration, Duration> {
        let used = elapsed.saturating_sub(self.waited);
        let left = match self.deadline.checked_sub(used) {
            Some(left) if !left.is_zero() => left,
            _ => return Err(self.deadline),
        };
        if elapsed >= self.max_time {
            return Err(self.max_time);
        }
        Ok(left)
    }
}

/// What a plugin's store holds: its memory cap, the capabilities it may
/// use, the services they call, and the call in progress.
pub(crate) struct HostState {
    limiter: StoreLimiter,
    grants: Grants,
    services: Services,
    /// The plugins whose calls wait for this one, this plugin last.
    chain: Vec<String>,
    /// Keeps the host's epoch ticker running and provides the
    /// suspension-resilient clock behind call deadlines.
    epochs: Arc<EpochTicker>,
    clock: Clock,
    /// The plugin's ID, which owns the types it registers.
    plugin: String,
    /// The running plugin's token, which holds its types until it stops.
    instance: u64,
    /// What the running plugin has read, in this store and the ones before.
    reads: Arc<Reads>,
    /// The lists read so far while the plugin draws its views, or `None`
    /// outside a draw.
    lists: Option<Lists>,
    /// The icons of the buttons in the view the plugin draws now, by node
    /// ID.
    icons: HashMap<String, ButtonIcon>,
    /// Extra control presentation hints collected during `render`.
    controls: crate::ViewControls,
    /// The graph of the view the plugin draws now, and the node it's in.
    graph: Option<(String, Arc<Picture>)>,
    /// How long until the view the plugin draws now draws again.
    redraw_after: Option<Duration>,
    /// Why the plugin said its current call is about to fail.
    reported: Option<String>,
}

/// The lists a plugin read while it draws its views, each with its
/// service's version when it was read.
#[derive(Default)]
pub(crate) struct Lists {
    /// Every file and folder.
    entries: Option<(u64, Vec<Listed>)>,
    /// The objects of each type.
    objects: HashMap<String, (u64, Vec<ObjectRecord>)>,
    /// The workspace's revision as the pass that read them started.
    revision: Option<u64>,
}

impl Lists {
    /// Start a drawing pass at the workspace's `revision`. The lists of the
    /// pass before stay only when nothing changed since it started.
    pub(crate) fn start_pass(&mut self, revision: Option<u64>) {
        if revision.is_none() || self.revision != revision {
            *self = Self {
                revision,
                ..Self::default()
            };
        }
    }
}

impl HostState {
    fn holds(&self, name: &str) -> bool {
        Capability::holds(&self.grants.read(), name)
    }

    /// The workspace service, when the plugin holds `workspace-read`.
    fn workspace(&self) -> Result<Arc<dyn WorkspaceReads>, types::Error> {
        if !self.holds("workspace-read") {
            return Err(types::Error::CapabilityNotDeclared(
                "workspace-read".to_owned(),
            ));
        }
        self.services
            .workspace
            .clone()
            .ok_or_else(|| types::Error::Failed("No workspace is open.".to_owned()))
    }

    /// `error` as the plugin sees it, worded in the display language.
    fn wit_error(&self, error: ServiceError) -> types::Error {
        if matches!(error, ServiceError::Failed(_)) {
            self.reads.note_failure();
        }
        match (error, &self.services.locale) {
            (ServiceError::Failed(message), Some(locale)) => {
                types::Error::Failed(locale.message(&message))
            }
            (error, _) => wit_error(error),
        }
    }

    /// Run `read` on the workspace service. Reading files and the index
    /// waits on the disk, which the call's deadline doesn't count.
    fn with_workspace<R>(
        &mut self,
        read: impl FnOnce(&dyn WorkspaceReads) -> Result<R, ServiceError>,
    ) -> Result<R, types::Error> {
        let workspace = self.workspace()?;
        self.waiting(|_| read(workspace.as_ref()))
            .map_err(|error| self.wit_error(error))
    }

    /// The object a link led to, as the plugin sees it. Where a link leads
    /// depends on what every file is called.
    fn linked(&self, object: Option<ObjectRead>) -> Option<workspace::Object> {
        self.reads.note_names();
        object.map(|object| {
            self.reads.note_item(&object.id);
            object_of(object)
        })
    }

    /// Run `wait`, which waits for something outside the plugin, without
    /// counting the time toward the call's deadline.
    fn waiting<R>(&mut self, wait: impl FnOnce(&mut Self) -> R) -> R {
        let started = self.epochs.elapsed();
        let result = wait(self);
        self.clock.waited += self.epochs.elapsed().saturating_sub(started);
        result
    }

    /// The object service, when the plugin holds `object-types` and
    /// registered `object_type`. A type the plugin doesn't hold, a note
    /// for one, gets the capability error: the capability covers the
    /// plugin's own types only.
    fn objects(&self, object_type: &str) -> Result<Arc<dyn WorkspaceObjects>, types::Error> {
        let refused = || types::Error::CapabilityNotDeclared(OBJECT_TYPES.to_owned());
        if !self.holds(OBJECT_TYPES) || !self.services.types.held_by(object_type, self.instance) {
            return Err(refused());
        }
        self.services
            .objects
            .clone()
            .ok_or_else(|| types::Error::Failed("No workspace is open.".to_owned()))
    }

    /// Run `call` on the object service `service`. Writing an object's file
    /// waits on the disk, which the call's deadline doesn't count, so a
    /// write that lands on a slow disk doesn't fail the plugin after its
    /// file changed.
    fn with_objects<R>(
        &mut self,
        service: Arc<dyn WorkspaceObjects>,
        call: impl FnOnce(&dyn WorkspaceObjects) -> Result<R, ServiceError>,
    ) -> Result<R, types::Error> {
        self.waiting(|_| call(service.as_ref()))
            .map_err(|error| self.wit_error(error))
    }

    /// The navigation service, when the plugin holds `views`.
    fn navigation(&self) -> Result<&dyn Navigation, types::Error> {
        if !self.holds("views") {
            return Err(types::Error::CapabilityNotDeclared("views".to_owned()));
        }
        self.services.navigation.as_deref().ok_or_else(|| {
            types::Error::Failed("Noura can't open anything for this plugin here.".to_owned())
        })
    }

    /// The AI service, when the plugin holds `ai`.
    fn ai(&self) -> Result<Arc<dyn AiChats>, types::Error> {
        if !self.holds("ai") {
            return Err(types::Error::CapabilityNotDeclared("ai".to_owned()));
        }
        self.services
            .ai
            .clone()
            .ok_or_else(|| types::Error::Failed("Noura can't reach AI providers here.".to_owned()))
    }

    /// Run `call` on the AI service. Reading and writing chat files is
    /// waiting, which the call's deadline doesn't count.
    fn with_ai<R>(
        &mut self,
        call: impl FnOnce(&dyn AiChats) -> Result<R, ServiceError>,
    ) -> Result<R, types::Error> {
        let ai = self.ai()?;
        self.reads.note_ai();
        self.waiting(|_| call(ai.as_ref()))
            .map_err(|error| self.wit_error(error))
    }

    /// The service `pick` takes from the services, when the plugin holds
    /// `capability`.
    fn service<T: ?Sized>(
        &self,
        capability: &str,
        pick: impl FnOnce(&Services) -> Option<Arc<T>>,
    ) -> Result<Arc<T>, types::Error> {
        if !self.holds(capability) {
            return Err(types::Error::CapabilityNotDeclared(capability.to_owned()));
        }
        pick(&self.services)
            .ok_or_else(|| types::Error::Failed(format!("Noura can't offer {capability} here.")))
    }

    /// The plugin's settings service. Reading and writing its files is
    /// waiting, which the call's deadline doesn't count.
    fn config(&self) -> Result<Arc<dyn PluginConfig>, ConfigError> {
        self.services
            .config
            .clone()
            .ok_or_else(|| ConfigError::Failed("Noura can't keep settings here.".to_owned()))
    }

    /// Run `call` on the speech service. Starting a recording opens a
    /// device, which the call's deadline doesn't count.
    fn with_speech<R>(
        &mut self,
        call: impl FnOnce(&dyn SpeechService) -> Result<R, ServiceError>,
    ) -> Result<R, types::Error> {
        let speech = self.service("speech", |services| services.speech.clone())?;
        self.waiting(|_| call(speech.as_ref()))
            .map_err(|error| self.wit_error(error))
    }

    /// Run `call` on the recording signals, as [`Self::with_speech`] does.
    fn with_signals<R>(
        &mut self,
        call: impl FnOnce(&dyn RecordingSignalsService) -> Result<R, ServiceError>,
    ) -> Result<R, types::Error> {
        let signals = self.service("speech", |services| services.recording_signals.clone())?;
        self.waiting(|_| call(signals.as_ref()))
            .map_err(|error| self.wit_error(error))
    }

    /// The object service for the object with the stable ID `id`, whose
    /// type is its prefix.
    fn objects_for(&self, id: &str) -> Result<Arc<dyn WorkspaceObjects>, types::Error> {
        let object_type = type_of_id(id).unwrap_or_default();
        self.objects(object_type)
    }

    /// The object service for a write to an object of `object_type`.
    /// Files of a type a host service writes, such as a chat, change only
    /// through that service, so the write is refused before it reaches
    /// any file.
    fn objects_to_write(
        &self,
        object_type: &str,
    ) -> Result<Arc<dyn WorkspaceObjects>, types::Error> {
        let service = self.objects(object_type)?;
        if SERVICE_WRITTEN_TYPES.contains(&object_type) {
            return Err(types::Error::Failed(
                "Noura writes chats, their messages, Orbs and their runs only through the ai \
                 interface."
                    .to_owned(),
            ));
        }
        Ok(service)
    }

    /// [`Self::objects_to_write`] for the object with the stable ID `id`.
    fn objects_to_write_for(&self, id: &str) -> Result<Arc<dyn WorkspaceObjects>, types::Error> {
        let object_type = type_of_id(id).unwrap_or_default();
        self.objects_to_write(object_type)
    }

    /// The object service for folder calls, which hold no object type of their
    /// own but still require the `object-types` capability.
    fn objects_for_folder(&self) -> Result<Arc<dyn WorkspaceObjects>, types::Error> {
        if !self.holds(OBJECT_TYPES) {
            return Err(types::Error::CapabilityNotDeclared(OBJECT_TYPES.to_owned()));
        }
        self.services
            .objects
            .clone()
            .ok_or_else(|| types::Error::Failed("No workspace is open.".to_owned()))
    }
}

impl types::Host for HostState {}

impl bindings::noura::plugin::ui::Host for HostState {}

impl workspace::Host for HostState {
    fn list_entries(
        &mut self,
    ) -> Result<Vec<Result<workspace::Entry, types::Error>>, types::Error> {
        let service = self.workspace()?;
        self.reads.note_names();
        let version = service.version();
        if let (Some(version), Some(lists)) = (version, &self.lists)
            && let Some((read_at, listed)) = &lists.entries
            && *read_at == version
        {
            return Ok(listed.iter().map(wit_entry).collect());
        }
        let listed = self.with_workspace(|workspace| workspace.list_entries())?;
        let entries = listed.iter().map(wit_entry).collect();
        // As with a list of objects, only one read between two changes is
        // kept.
        if let (Some(version), Some(lists)) = (version, &mut self.lists)
            && service.version() == Some(version)
        {
            lists.entries = Some((version, listed));
        }
        Ok(entries)
    }

    /// The workspace's revision, with the versions of the object types and of
    /// what runs. A plugin can list its objects only while their type is its
    /// own, whose schema says which properties are wrong, and it keeps other
    /// plugins' answers by this number too. All three only grow, so their
    /// sum differs after any of them changes.
    fn revision(&mut self) -> Option<u64> {
        // Counted before the files, as a change that lands in between must
        // be newer.
        let types = self.services.types.generation();
        let running = self
            .services
            .router
            .upgrade()
            .map_or(0, |router| router.version());
        self.with_workspace(|workspace| Ok(workspace.revision()))
            .ok()
            .flatten()
            .map(|files| files.wrapping_add(types).wrapping_add(running))
    }

    fn read_file(&mut self, path: String) -> Result<workspace::File, types::Error> {
        self.workspace()?;
        let path = WorkspacePath::new(&path).map_err(|error| self.wit_error(error))?;
        self.reads.note_item(path.as_str());
        let file = self.with_workspace(|workspace| workspace.read_file(&path))?;
        Ok(workspace::File {
            path: file.path.as_str().to_owned(),
            bytes: file.bytes,
            revision: file.revision,
        })
    }

    fn read_object(&mut self, id: String) -> Result<workspace::Object, types::Error> {
        self.reads.note_item(&id);
        let object = self.with_workspace(|workspace| workspace.read_object(&id))?;
        Ok(object_of(object))
    }

    fn read_object_at(&mut self, path: String) -> Result<workspace::Object, types::Error> {
        self.workspace()?;
        let path = WorkspacePath::new(&path).map_err(|error| self.wit_error(error))?;
        self.reads.note_item(path.as_str());
        let object = self.with_workspace(|workspace| workspace.read_object_at(&path))?;
        Ok(object_of(object))
    }

    fn link_to(&mut self, id: String) -> Result<String, types::Error> {
        self.reads.note_names();
        self.with_workspace(|workspace| workspace.link_to(&id))
    }

    fn restricted_folder(&mut self, path: String) -> Result<Option<String>, types::Error> {
        self.workspace()?;
        let path = WorkspacePath::new(&path).map_err(|error| self.wit_error(error))?;
        self.reads.note_names();
        self.with_workspace(|workspace| workspace.restricted_folder(&path))
    }

    fn resolve_link(
        &mut self,
        link: String,
        from: Option<String>,
    ) -> Result<Option<workspace::Object>, types::Error> {
        self.workspace()?;
        let from = from
            .map(|path| WorkspacePath::new(&path))
            .transpose()
            .map_err(|error| self.wit_error(error))?;
        let object =
            self.with_workspace(|workspace| workspace.resolve_link(&link, from.as_ref()))?;
        Ok(self.linked(object))
    }

    fn resolve_typed_link(
        &mut self,
        link: String,
        from: Option<String>,
        object_type: String,
    ) -> Result<Option<workspace::Object>, types::Error> {
        self.workspace()?;
        let from = from
            .map(|path| WorkspacePath::new(&path))
            .transpose()
            .map_err(|error| self.wit_error(error))?;
        let object = self.with_workspace(|workspace| {
            workspace.resolve_typed_link(&link, from.as_ref(), &object_type)
        })?;
        Ok(self.linked(object))
    }
}

/// An item of a workspace listing as a plugin reads it.
fn wit_entry(listed: &Listed) -> Result<workspace::Entry, types::Error> {
    match listed {
        Listed::Entry(entry) => Ok(workspace::Entry {
            path: entry.path.as_str().to_owned(),
            kind: match entry.kind {
                EntryKind::File => workspace::EntryKind::File,
                EntryKind::Folder => workspace::EntryKind::Folder,
            },
            object_id: entry.object_id.clone(),
            object_type: entry.object_type.clone(),
            revision: entry.revision.clone(),
        }),
        Listed::Unsupported => Err(types::Error::UnsupportedPath),
    }
}

impl speech::Host for HostState {
    fn models(&mut self) -> Result<Vec<speech::Model>, types::Error> {
        self.with_speech(|speech| speech.models())
    }

    fn microphones(&mut self) -> Result<Vec<speech::Microphone>, types::Error> {
        self.with_speech(|speech| speech.microphones())
    }

    fn read_preferences(&mut self) -> Result<speech::Preferences, types::Error> {
        self.with_speech(|speech| speech.preferences())
    }

    fn set_preferences(&mut self, preferences: speech::Preferences) -> Result<(), types::Error> {
        self.with_speech(|speech| speech.set_preferences(preferences))
    }

    fn start(&mut self, options: speech::RecordingOptions) -> Result<String, types::Error> {
        check_sources(&options)?;
        self.with_speech(|speech| speech.start(options))
    }

    fn read_recording(&mut self, id: String) -> Result<speech::Recording, types::Error> {
        let mut recording = self.with_speech(|speech| speech.read_recording(&id))?;
        // Why it failed, worded in the display language as errors are.
        if let Some(locale) = &self.services.locale {
            recording.failure = recording.failure.map(|failure| locale.message(&failure));
        }
        Ok(recording)
    }

    fn stop(&mut self, id: String) -> Result<(), types::Error> {
        self.with_speech(|speech| speech.stop(&id))
    }

    fn cancel(&mut self, id: String) -> Result<(), types::Error> {
        self.with_speech(|speech| speech.cancel(&id))
    }

    fn save_audio(&mut self, id: String, object: String) -> Result<String, types::Error> {
        // The audio goes beside one of the plugin's own objects only.
        let object_type = type_of_id(&object).unwrap_or_default().to_owned();
        if !self.holds(OBJECT_TYPES) || !self.services.types.held_by(&object_type, self.instance) {
            return Err(types::Error::CapabilityNotDeclared(OBJECT_TYPES.to_owned()));
        }
        self.with_speech(|speech| speech.save_audio(&id, &object))
            .map(|path| path.as_str().to_owned())
    }

    fn keep_audio(&mut self, id: String, days: u32) -> Result<(), types::Error> {
        self.with_speech(|speech| speech.keep_audio(&id, days))
    }

    fn forget(&mut self, id: String) -> Result<(), types::Error> {
        self.with_speech(|speech| speech.forget(&id))
    }

    fn remember_dictation(&mut self, text: String) -> Result<(), types::Error> {
        self.with_speech(|speech| speech.remember_dictation(&text))
    }

    fn last_dictation(&mut self) -> Result<Option<String>, types::Error> {
        self.with_speech(|speech| speech.last_dictation())
    }
}

impl recording_signals::Host for HostState {
    fn indicator_available(&mut self) -> Result<bool, types::Error> {
        self.with_signals(|signals| signals.indicator_available())
    }

    fn start(
        &mut self,
        options: speech::RecordingOptions,
        signals: RecordingSignals,
    ) -> Result<String, types::Error> {
        check_sources(&options)?;
        self.with_signals(|service| service.start(options, signals))
    }

    fn hands_free(&mut self, id: String) -> Result<(), types::Error> {
        self.with_signals(|signals| signals.hands_free(&id))
    }

    fn set_next_waiting(&mut self, id: String, waiting: bool) -> Result<(), types::Error> {
        self.with_signals(|signals| signals.set_next_waiting(&id, waiting))
    }

    fn finish(&mut self, id: String, outcome: RecordingOutcome) -> Result<(), types::Error> {
        self.with_signals(|signals| signals.finish(&id, outcome))
    }

    fn preview(&mut self, signals: RecordingSignals) -> Result<(), types::Error> {
        self.with_signals(|service| service.preview(signals))
    }
}

/// A recording needs something to hear.
fn check_sources(options: &speech::RecordingOptions) -> Result<(), types::Error> {
    if options.sources.is_empty() {
        return Err(types::Error::Failed(
            "A recording needs at least one source.".to_owned(),
        ));
    }
    Ok(())
}

impl global_shortcuts::Host for HostState {
    fn shortcuts(&mut self) -> Result<Vec<global_shortcuts::Shortcut>, types::Error> {
        let service = self.service("global-shortcuts", |services| services.shortcuts.clone())?;
        service.shortcuts().map_err(|error| self.wit_error(error))
    }
}

impl paste::Host for HostState {
    fn paste(&mut self, text: String, method: paste::Method) -> Result<(), types::Error> {
        let service = self.service("paste", |services| services.paste.clone())?;
        // Waiting for the target app to read the clipboard doesn't count
        // toward the deadline.
        self.waiting(|_| service.paste(&text, method))
            .map_err(|error| self.wit_error(error))
    }

    fn copy(&mut self, text: String) -> Result<(), types::Error> {
        let service = self.service("paste", |services| services.paste.clone())?;
        service.copy(&text).map_err(|error| self.wit_error(error))
    }
}

impl menu_bar::Host for HostState {
    fn set_entries(&mut self, entries: Vec<menu_bar::Entry>) -> Result<(), types::Error> {
        let service = self.service("menu-bar-items", |services| services.menu_bar.clone())?;
        check_menu_entries(&entries)?;
        service
            .set_entries(entries)
            .map_err(|error| self.wit_error(error))
    }
}

impl events::Host for HostState {
    fn emit(&mut self, event: String, object: Option<String>) -> Result<(), types::Error> {
        let service = self.service("events", |services| services.events.clone())?;
        let declared = Capability::events(&self.grants.read())
            .iter()
            .any(|known| known.id == event);
        if !declared {
            return Err(types::Error::Failed(format!(
                "The manifest declares no event \u{201c}{event}\u{201d}."
            )));
        }
        if object
            .as_deref()
            .is_some_and(|id| id.is_empty() || id.len() > 256 || id.chars().any(char::is_control))
        {
            return Err(types::Error::Failed(
                "An event names an object by its stable ID.".to_owned(),
            ));
        }
        service
            .emit(&event, object.as_deref())
            .map_err(|error| self.wit_error(error))
    }
}

impl config::Host for HostState {
    fn load(&mut self, scope: ConfigScope) -> Result<Option<String>, ConfigError> {
        let service = self.config()?;
        self.waiting(|_| service.load(scope))
    }

    fn save(&mut self, scope: ConfigScope, json: String) -> Result<(), ConfigError> {
        let service = self.config()?;
        self.waiting(|_| service.save(scope, &json))
    }
}

impl notifications::Host for HostState {
    fn notify(&mut self, notification: Notification) -> Result<(), types::Error> {
        let service = self.service("notifications", |services| services.notifications.clone())?;
        check_notification(&notification)?;
        service
            .notify(notification)
            .map_err(|error| self.wit_error(error))
    }

    fn notify_after(
        &mut self,
        notification: Notification,
        seconds: u32,
    ) -> Result<(), types::Error> {
        let service = self.service("notifications", |services| services.notifications.clone())?;
        check_notification(&notification)?;
        if !(1..=MAX_NOTIFICATION_WAIT).contains(&seconds) {
            return Err(types::Error::Failed(
                "A notification waits from 1 to 86400 seconds.".to_owned(),
            ));
        }
        service
            .notify_after(notification, Duration::from_secs(seconds.into()))
            .map_err(|error| self.wit_error(error))
    }

    fn withdraw(&mut self, id: String) -> Result<(), types::Error> {
        let service = self.service("notifications", |services| services.notifications.clone())?;
        service.withdraw(&id).map_err(|error| self.wit_error(error))
    }
}

/// The longest a notification waits for its time, in seconds: a day.
const MAX_NOTIFICATION_WAIT: u32 = 24 * 60 * 60;

/// The most actions one notification holds.
const MAX_NOTIFICATION_ACTIONS: usize = 3;

/// The longest title, body, ID or action label of a notification, in
/// characters.
const MAX_NOTIFICATION_TEXT: usize = 300;

/// A notification shows a title of text, at most three actions with
/// distinct IDs and labels of text, and nothing too long.
fn check_notification(notification: &Notification) -> Result<(), types::Error> {
    let refused = |message: &str| Err(types::Error::Failed(message.to_owned()));
    let text = |value: &str| {
        value.chars().count() <= MAX_NOTIFICATION_TEXT && !value.chars().any(char::is_control)
    };
    if notification.id.is_empty() || !text(&notification.id) {
        return refused("A notification needs an ID of text.");
    }
    if notification.title.trim().is_empty() || !text(&notification.title) {
        return refused("A notification needs a title of text.");
    }
    if !text(&notification.body) {
        return refused("A notification's body is one line of text.");
    }
    if notification.actions.len() > MAX_NOTIFICATION_ACTIONS {
        return refused("A notification holds at most 3 actions.");
    }
    for (index, action) in notification.actions.iter().enumerate() {
        if action.id.is_empty()
            || !text(&action.id)
            || action.label.trim().is_empty()
            || !text(&action.label)
        {
            return refused("A notification's action needs an ID and a label of text.");
        }
        if notification.actions[..index]
            .iter()
            .any(|known| known.id == action.id)
        {
            return refused("A notification lists an action twice.");
        }
    }
    Ok(())
}

/// The most entries a plugin may show in the menu bar menu.
const MAX_MENU_ENTRIES: usize = 200;

/// Why a plugin that may reach `hosts` can't open `url`: it isn't a plain
/// HTTPS address on one of them.
pub fn check_openable(url: &str, hosts: &[String]) -> Result<(), String> {
    let parsed = url::Url::parse(url).map_err(|_| "That isn't a web address.".to_owned())?;
    let host = parsed.host_str().unwrap_or_default();
    if parsed.scheme() != "https"
        || parsed.port().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err("A plugin opens only plain HTTPS addresses.".to_owned());
    }
    if hosts.iter().any(|known| known.eq_ignore_ascii_case(host)) {
        return Ok(());
    }
    Err(format!(
        "The plugin may not open {host}. List it under the network capability."
    ))
}

/// Refuse entries that can't make a menu: an ID twice, an empty label on
/// an item or a submenu, or a parent that isn't an earlier submenu.
fn check_menu_entries(entries: &[menu_bar::Entry]) -> Result<(), types::Error> {
    let refuse = |message: String| Err(types::Error::Failed(message));
    if entries.len() > MAX_MENU_ENTRIES {
        return refuse(format!(
            "A plugin shows at most {MAX_MENU_ENTRIES} menu entries."
        ));
    }
    let mut seen: Vec<(&str, bool)> = Vec::new();
    for entry in entries {
        if entry.id.is_empty() || seen.iter().any(|(id, _)| *id == entry.id) {
            return refuse(format!(
                "The menu entry ID \u{201c}{}\u{201d} is empty or taken.",
                entry.id
            ));
        }
        let separator = matches!(entry.kind, menu_bar::EntryKind::Separator);
        if !separator && entry.label.trim().is_empty() {
            return refuse(format!("The menu entry {} needs a label.", entry.id));
        }
        if let Some(parent) = &entry.parent
            && !seen.iter().any(|(id, submenu)| id == parent && *submenu)
        {
            return refuse(format!(
                "The menu entry {} names {parent}, which isn't an earlier submenu.",
                entry.id
            ));
        }
        seen.push((
            &entry.id,
            matches!(entry.kind, menu_bar::EntryKind::Submenu),
        ));
    }
    Ok(())
}

/// An object read from the workspace, as it crosses the boundary.
fn object_of(object: ObjectRead) -> workspace::Object {
    workspace::Object {
        id: object.id,
        object_type: object.object_type,
        title: object.title,
        path: object.path.as_str().to_owned(),
        body: object.body,
        properties: object.properties,
        revision: object.revision,
    }
}

impl network::Host for HostState {
    fn fetch(&mut self, request: network::Request) -> Result<network::Response, types::Error> {
        let hosts = {
            let grants = self.grants.read();
            if !Capability::holds(&grants, "network") {
                return Err(types::Error::CapabilityNotDeclared("network".to_owned()));
            }
            Capability::hosts(&grants)
        };
        let Some(requests) = self.services.network.clone() else {
            return Err(types::Error::Failed(
                "Noura can't send network requests here.".to_owned(),
            ));
        };
        let request = HostRequest {
            method: match request.method {
                network::Method::Get => WebMethod::Get,
                network::Method::Head => WebMethod::Head,
                network::Method::Post => WebMethod::Post,
                network::Method::Put => WebMethod::Put,
                network::Method::Patch => WebMethod::Patch,
                network::Method::Delete => WebMethod::Delete,
            },
            url: request.url,
            headers: request
                .headers
                .into_iter()
                .map(|header| (header.name, header.value))
                .collect(),
            body: request.body,
        };
        let response = self.waiting(|_| {
            requests
                .send_blocking(request, &hosts)
                .map_err(network_error)
        })?;
        Ok(network::Response {
            status: response.status,
            url: response.url,
            headers: response
                .headers
                .into_iter()
                .map(|(name, value)| network::Header { name, value })
                .collect(),
            body: response.body,
        })
    }
}

impl command_calls::Host for HostState {
    fn call(
        &mut self,
        plugin: String,
        command: String,
        input: String,
    ) -> Result<String, types::Error> {
        {
            let grants = self.grants.read();
            if !Capability::holds(&grants, "commands") {
                return Err(types::Error::CapabilityNotDeclared("commands".to_owned()));
            }
            if !Capability::allows_target(&grants, &plugin, &command) {
                return Err(types::Error::TargetNotDeclared(format!(
                    "{plugin}/{command}"
                )));
            }
        }
        let Some(router) = self.services.router.upgrade() else {
            return Err(types::Error::TargetUnavailable(format!(
                "{plugin}/{command}"
            )));
        };
        let chain = self.chain.clone();
        let answer = self.waiting(|_| router.call(&chain, &plugin, &command, &input));
        if let Some(workspace) = &self.services.workspace {
            workspace.heard_from(&plugin);
        }
        if let Some(called) = router.reads(&plugin) {
            self.reads.absorb(&called);
        }
        if answer.is_err() {
            self.reads.note_failure();
        }
        answer
    }
}

impl HostState {
    /// The time now. What a plugin shows from it may differ tomorrow.
    fn reading(&self) -> ClockReading {
        let reading = match &self.services.clock {
            Some(clock) => clock.now(),
            None => ClockReading::system(),
        };
        self.reads.note_day(reading.day());
        reading
    }
}

impl clock::Host for HostState {
    fn now(&mut self) -> clock::Reading {
        let reading = self.reading();
        clock::Reading {
            instant: reading.instant,
            time_zone: reading.time_zone,
        }
    }

    fn today(&mut self) -> String {
        self.reading().date()
    }

    fn redraw_after(&mut self, seconds: u32) {
        self.redraw_after = Some(Duration::from_secs(seconds.max(1).into()));
    }
}

impl errors::Host for HostState {
    fn report(&mut self, message: String) {
        // One line of text, so it can't pass for more than an error.
        let words = message.split_whitespace().collect::<Vec<_>>().join(" ");
        let line: String = words
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_REPORT)
            .collect();
        self.reported = (!line.is_empty()).then_some(line);
    }
}

impl locale::Host for HostState {
    fn current(&mut self) -> String {
        match &self.services.locale {
            Some(locale) => locale.current(),
            None => "en".to_owned(),
        }
    }
}

impl buttons::Host for HostState {
    fn set_icon(&mut self, node: String, icon: ButtonIcon) {
        // A view holds no more buttons than nodes.
        if self.icons.len() < MAX_NODES || self.icons.contains_key(&node) {
            self.icons.insert(node, icon);
        }
    }
}

impl controls::Host for HostState {
    fn set_item_icon(&mut self, node: String, icon: ItemIcon) {
        if self.controls.item_icons.len() < MAX_NODES
            || self.controls.item_icons.contains_key(&node)
        {
            self.controls.item_icons.insert(node, icon);
        }
    }

    fn set_chip(
        &mut self,
        node: String,
        icon: Option<ChipIcon>,
        detail: Option<String>,
        marks: Vec<ChipIcon>,
    ) {
        if self.controls.chips.len() < MAX_NODES || self.controls.chips.contains_key(&node) {
            self.controls.chips.insert(
                node,
                crate::ChipStyle {
                    icon,
                    detail,
                    marks,
                },
            );
        }
    }

    fn attach_popover(&mut self, trigger: String, panel: String) {
        if self.controls.attached_popovers.len() < MAX_NODES
            || self.controls.attached_popovers.contains_key(&trigger)
        {
            self.controls.attached_popovers.insert(trigger, panel);
        }
    }

    fn set_pill_strip(&mut self, panel: String) {
        if self.controls.pill_strips.len() < MAX_NODES || self.controls.pill_strips.contains(&panel)
        {
            self.controls.pill_strips.insert(panel);
        }
    }
}

impl links::Host for HostState {
    fn every(&mut self) -> Result<links::LinkGraph, types::Error> {
        self.reads.note_everything();
        let mut graph = self.with_workspace(|workspace| workspace.link_graph())?;
        graph.limit(MAX_DOTS, MAX_LINES);
        Ok(links::LinkGraph {
            files: graph
                .files
                .into_iter()
                .map(|file| links::LinkedFile {
                    path: file.path,
                    id: file.object_id,
                    object_type: file.object_type,
                    missing: file.missing,
                })
                .collect(),
            links: graph.links,
            cut: graph.cut,
        })
    }
}

impl graph::Host for HostState {
    fn draw(&mut self, node: String, picture: Picture) -> Result<(), types::Error> {
        if !self.holds("views") {
            return Err(types::Error::CapabilityNotDeclared("views".to_owned()));
        }
        check_picture(&picture).map_err(types::Error::Failed)?;
        self.graph = Some((node, Arc::new(picture)));
        Ok(())
    }
}

impl navigation::Host for HostState {
    fn open_object(
        &mut self,
        id: String,
        placement: navigation::Placement,
    ) -> Result<(), types::Error> {
        self.navigation()?
            .open_object(&id, placement)
            .map_err(|error| self.wit_error(error))
    }

    fn open_path(
        &mut self,
        path: String,
        placement: navigation::Placement,
    ) -> Result<(), types::Error> {
        self.navigation()?
            .open_path(&path, placement)
            .map_err(|error| self.wit_error(error))
    }

    fn links_from(&mut self, node: String, path: String) -> Result<(), types::Error> {
        self.navigation()?
            .links_from(&node, &path)
            .map_err(|error| self.wit_error(error))
    }

    fn open_url(&mut self, url: String) -> Result<(), types::Error> {
        let navigation = self.navigation()?;
        if self.services.opens_own_hosts_only {
            let hosts = Capability::hosts(&self.grants.read());
            check_openable(&url, &hosts).map_err(types::Error::NetworkRefused)?;
        }
        navigation
            .open_url(&url)
            .map_err(|error| self.wit_error(error))
    }

    fn open_page(&mut self, page: String) -> Result<(), types::Error> {
        self.navigation()?
            .open_page(&page)
            .map_err(|error| self.wit_error(error))
    }

    fn open_settings(&mut self, section: navigation::SettingsSection) -> Result<(), types::Error> {
        // A plugin with a page in Settings may open Settings too.
        let navigation = if self.holds("settings") && !self.holds("views") {
            self.services.navigation.as_deref().ok_or_else(|| {
                types::Error::Failed("Noura can't open anything for this plugin here.".to_owned())
            })?
        } else {
            self.navigation()?
        };
        navigation
            .open_settings(section)
            .map_err(|error| self.wit_error(error))
    }

    fn trash_object(&mut self, id: String) -> Result<(), types::Error> {
        // Only objects of the plugin's own types, as for its writes.
        self.objects_for(&id)?;
        self.navigation()?
            .trash_object(&id)
            .map_err(|error| self.wit_error(error))
    }
}

impl ai::Host for HostState {
    fn providers(&mut self) -> Result<Vec<ai::Provider>, types::Error> {
        self.with_ai(|ai| ai.providers())
    }

    fn models(&mut self) -> Result<Vec<ai::Model>, types::Error> {
        self.with_ai(|ai| ai.models())
    }

    fn levels(&mut self) -> Result<Vec<ai::ModelLevels>, types::Error> {
        self.with_ai(|ai| ai.levels())
    }

    fn chats(&mut self) -> Result<Vec<ai::Chat>, types::Error> {
        self.with_ai(|ai| ai.chats())
    }

    fn read_chat(&mut self, id: String) -> Result<(ai::Chat, Vec<ai::Message>), types::Error> {
        self.with_ai(|ai| ai.read_chat(&id))
    }

    fn create_chat(&mut self) -> Result<ai::Chat, types::Error> {
        self.with_ai(|ai| ai.create_chat())
    }

    fn rename_chat(
        &mut self,
        id: String,
        title: String,
        expected_revision: String,
    ) -> Result<ai::Chat, types::Error> {
        self.with_ai(|ai| ai.rename_chat(&id, &title, &expected_revision))
    }

    fn set_retention(
        &mut self,
        id: String,
        retention: ai::Retention,
        expected_revision: String,
    ) -> Result<ai::Chat, types::Error> {
        self.with_ai(|ai| ai.set_retention(&id, retention, &expected_revision))
    }

    fn workspace_tools(&mut self) -> Result<Vec<ai::ToolDefinition>, types::Error> {
        self.with_ai(|ai| ai.workspace_tools())
    }

    fn send(&mut self, request: ai::Request) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.send(request))
    }

    fn send_along(&mut self, request: ai::Request) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.send_along(request))
    }

    fn pending_messages(&mut self, chat: String) -> Result<Vec<String>, types::Error> {
        self.with_ai(|ai| ai.pending_messages(&chat))
    }

    fn answer_tools(
        &mut self,
        run: String,
        results: Vec<ai::ToolResult>,
        tools: Vec<ai::ToolDefinition>,
    ) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.answer_tools(&run, results, tools))
    }

    fn run_tools(&mut self, run: String) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.run_tools(&run))
    }

    fn resume(
        &mut self,
        chat: String,
        provider: String,
        tools: Vec<ai::ToolDefinition>,
    ) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.resume(&chat, &provider, tools))
    }

    fn read_run(&mut self, id: String) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.read_run(&id))
    }

    fn stop(&mut self, id: String) -> Result<(), types::Error> {
        self.with_ai(|ai| ai.stop(&id))
    }

    fn orbs(&mut self) -> Result<Vec<ai::Orb>, types::Error> {
        self.with_ai(|ai| ai.orbs())
    }

    fn create_orb(&mut self, title: String) -> Result<ai::Orb, types::Error> {
        self.with_ai(|ai| ai.create_orb(&title))
    }

    fn read_orb(
        &mut self,
        id: String,
    ) -> Result<(ai::Orb, Option<ai::Chat>, Vec<ai::Message>), types::Error> {
        self.with_ai(|ai| ai.read_orb(&id))
    }

    fn orb_runs(&mut self, id: String, limit: u32) -> Result<Vec<ai::OrbRun>, types::Error> {
        self.with_ai(|ai| ai.orb_runs(&id, limit))
    }

    fn chat_runs(&mut self, chat: String) -> Result<Vec<ai::ChatRun>, types::Error> {
        self.with_ai(|ai| ai.chat_runs(&chat))
    }

    fn undo_run(&mut self, run: String) -> Result<ai::ChatRun, types::Error> {
        self.with_ai(|ai| ai.undo_run(&run))
    }

    fn send_to_orb(&mut self, id: String, message: String) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.send_to_orb(&id, &message))
    }

    fn run_orb(&mut self, id: String) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.run_orb(&id))
    }

    fn update_orb(
        &mut self,
        id: String,
        changes: ai::OrbChanges,
        expected_revision: String,
    ) -> Result<ai::Orb, types::Error> {
        self.with_ai(|ai| ai.update_orb(&id, changes, &expected_revision))
    }

    fn orb_level(&mut self, id: String) -> Result<Option<ai::EffortLevel>, types::Error> {
        self.with_ai(|ai| ai.orb_level(&id))
    }

    fn set_orb_level(
        &mut self,
        id: String,
        level: Option<ai::EffortLevel>,
        expected_revision: String,
    ) -> Result<ai::Orb, types::Error> {
        self.with_ai(|ai| ai.set_orb_level(&id, level, &expected_revision))
    }

    fn set_orb_paused(
        &mut self,
        id: String,
        paused: bool,
        expected_revision: String,
    ) -> Result<ai::Orb, types::Error> {
        self.with_ai(|ai| ai.set_orb_paused(&id, paused, &expected_revision))
    }

    fn delete_orb(&mut self, id: String, expected_revision: String) -> Result<(), types::Error> {
        self.with_ai(|ai| ai.delete_orb(&id, &expected_revision))
    }

    fn orbs_held(&mut self) -> Result<bool, types::Error> {
        self.with_ai(|ai| ai.orbs_held())
    }

    fn keep_orbs_running(&mut self, keep: bool) -> Result<(), types::Error> {
        self.with_ai(|ai| ai.keep_orbs_running(keep))
    }

    fn review_orb(&mut self, id: String) -> Result<(), types::Error> {
        self.with_ai(|ai| ai.review_orb(&id))
    }

    fn home(&mut self) -> Result<ai::OrbsHome, types::Error> {
        self.with_ai(|ai| ai.home())
    }

    fn start_run(
        &mut self,
        orb: String,
        message: String,
        place: String,
    ) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.start_run(&orb, &message, &place))
    }

    fn read_run_view(&mut self, run: String) -> Result<ai::RunView, types::Error> {
        self.with_ai(|ai| ai.read_run_view(&run))
    }

    fn chat_flow(
        &mut self,
        chat: String,
        locale: String,
    ) -> Result<Vec<ai::FlowItem>, types::Error> {
        self.with_ai(|ai| ai.chat_flow(&chat, &locale))
    }

    fn attach_to(&mut self, composer: String, to: String) -> Result<(), types::Error> {
        self.with_ai(|ai| ai.attach_to(&composer, &to))
    }

    fn attachments(&mut self, to: String) -> Result<Vec<ai::Attachment>, types::Error> {
        self.with_ai(|ai| ai.attachments(&to))
    }

    fn suggestions(&mut self) -> Result<Vec<ai::Suggestion>, types::Error> {
        self.with_ai(|ai| ai.suggestions())
    }

    fn start_suggestion(&mut self, id: String) -> Result<ai::Run, types::Error> {
        self.with_ai(|ai| ai.start_suggestion(&id))
    }

    fn hide_suggestion(&mut self, id: String) -> Result<(), types::Error> {
        self.with_ai(|ai| ai.hide_suggestion(&id))
    }

    fn create_orb_from_request(
        &mut self,
        request: String,
        schedule: String,
    ) -> Result<ai::Orb, types::Error> {
        self.with_ai(|ai| ai.create_orb_from_request(&request, &schedule))
    }

    fn suggestions_due(&mut self) -> Result<(), types::Error> {
        self.with_ai(|ai| ai.suggestions_due())
    }

    fn tool_ask(&mut self, name: String, arguments: String) -> Result<String, types::Error> {
        self.with_ai(|ai| ai.tool_ask(&name, &arguments))
    }

    fn tool_step(
        &mut self,
        name: String,
        arguments: String,
        output: Option<String>,
        done: bool,
    ) -> Result<String, types::Error> {
        self.with_ai(|ai| ai.tool_step(&name, &arguments, output.as_deref(), done))
    }

    fn sign_in_with_chatgpt(&mut self) -> Result<(), types::Error> {
        self.with_ai(|ai| ai.sign_in_with_chatgpt())
    }

    fn web_ready(&mut self) -> Result<bool, types::Error> {
        self.with_ai(|ai| ai.web_ready())
    }

    fn web_search(
        &mut self,
        query: String,
        max_results: Option<u32>,
    ) -> Result<Vec<ai::WebResult>, ai::WebError> {
        // The request goes out from the app, through local-core's web
        // access boundary: the plugin has no socket of its own.
        let ai = self.ai().map_err(ai::WebError::Refused)?;
        self.waiting(|_| ai.web_search(&query, max_results))
            .map_err(ai::WebError::Failed)
    }

    fn web_fetch(&mut self, url: String) -> Result<ai::WebPage, ai::WebError> {
        let ai = self.ai().map_err(ai::WebError::Refused)?;
        self.waiting(|_| ai.web_fetch(&url))
            .map_err(ai::WebError::Failed)
    }

    fn complete(
        &mut self,
        request: ai::CompletionRequest,
    ) -> Result<ai::Completion, ai::CompletionError> {
        let ai = self.ai().map_err(ai::CompletionError::Refused)?;
        if request.prompt.trim().is_empty() {
            return Err(ai::CompletionError::Failed(ai::Failure {
                code: "empty_prompt".to_owned(),
                message: "The prompt is empty.".to_owned(),
            }));
        }
        self.waiting(|_| ai.complete(request))
            .map_err(ai::CompletionError::Failed)
    }
}

impl objects::Host for HostState {
    fn create(&mut self, object: objects::NewObject) -> Result<objects::Object, types::Error> {
        let service = self.objects_to_write(&object.object_type)?;
        let path = object
            .path
            .as_deref()
            .map(WorkspacePath::new)
            .transpose()
            .map_err(|error| self.wit_error(error))?;
        let new = NewObject {
            object_type: object.object_type,
            title: object.title,
            path,
            body: object.body,
            properties: json_object(&object.properties)?,
        };
        self.with_objects(service, |service| service.create(new))
            .map(wit_object)
    }

    fn get(&mut self, id: String) -> Result<objects::Object, types::Error> {
        let service = self.objects_for(&id)?;
        self.reads.note_item(&id);
        self.with_objects(service, |service| service.get(&id))
            .map(wit_object)
    }

    /// While the plugin draws, a list read since the workspace last changed
    /// answers again without reading the files.
    fn list(&mut self, object_type: String) -> Result<Vec<objects::Object>, types::Error> {
        let service = self.objects(&object_type)?;
        self.reads.note_type(&object_type);
        let version = service.version();
        if let (Some(version), Some(lists)) = (version, &self.lists)
            && let Some((read_at, listed)) = lists.objects.get(&object_type)
            && *read_at == version
        {
            return Ok(listed.iter().cloned().map(wit_object).collect());
        }
        let listed = self.with_objects(service.clone(), |service| service.list(&object_type))?;
        // A list read while the workspace changed may already be out of
        // date, so only one read between two changes is kept.
        if let (Some(version), Some(lists)) = (version, &mut self.lists)
            && service.version() == Some(version)
        {
            lists.objects.insert(object_type, (version, listed.clone()));
        }
        Ok(listed.into_iter().map(wit_object).collect())
    }

    fn update(
        &mut self,
        id: String,
        expected_revision: String,
        changes: objects::Changes,
    ) -> Result<objects::Object, types::Error> {
        let service = self.objects_to_write_for(&id)?;
        let changes = ObjectChanges {
            body: changes.body,
            properties: json_object(&changes.properties)?,
            remove: changes.remove,
        };
        self.with_objects(service, |service| {
            service.update(&id, &expected_revision, changes)
        })
        .map(wit_object)
    }

    fn move_to(
        &mut self,
        id: String,
        expected_revision: String,
        path: String,
    ) -> Result<objects::Object, types::Error> {
        let service = self.objects_to_write_for(&id)?;
        let path = WorkspacePath::new(&path).map_err(|error| self.wit_error(error))?;
        self.with_objects(service, |service| {
            service.move_to(&id, &expected_revision, &path)
        })
        .map(wit_object)
    }

    fn delete(&mut self, id: String, expected_revision: String) -> Result<(), types::Error> {
        let service = self.objects_to_write_for(&id)?;
        self.with_objects(service, |service| service.delete(&id, &expected_revision))
    }

    fn move_folder(
        &mut self,
        id: String,
        expected_revision: String,
        folder: String,
    ) -> Result<objects::Object, types::Error> {
        let service = self.objects_to_write_for(&id)?;
        let folder = WorkspacePath::new(&folder).map_err(|error| self.wit_error(error))?;
        // The folder's objects must be ones the plugin may write itself.
        let (types, instance) = (self.services.types.clone(), self.instance);
        let may_write = |object_type: &str| {
            types.held_by(object_type, instance) && !SERVICE_WRITTEN_TYPES.contains(&object_type)
        };
        self.with_objects(service, |service| {
            service.move_folder(&id, &expected_revision, &folder, &may_write)
        })
        .map(wit_object)
    }

    fn create_folder(&mut self, folder: String) -> Result<(), types::Error> {
        let service = self.objects_for_folder()?;
        let folder = WorkspacePath::new(&folder).map_err(|error| self.wit_error(error))?;
        self.with_objects(service, |service| service.create_folder(&folder))
    }

    fn rename_folder(&mut self, from: String, to: String) -> Result<(), types::Error> {
        let service = self.objects_for_folder()?;
        let from = WorkspacePath::new(&from).map_err(|error| self.wit_error(error))?;
        let to = WorkspacePath::new(&to).map_err(|error| self.wit_error(error))?;
        let (types, instance) = (self.services.types.clone(), self.instance);
        let may_write = |object_type: &str| {
            types.held_by(object_type, instance) && !SERVICE_WRITTEN_TYPES.contains(&object_type)
        };
        self.with_objects(service, |service| {
            service.rename_folder(&from, &to, &may_write)
        })
    }

    fn delete_folder(&mut self, folder: String) -> Result<(), types::Error> {
        let service = self.objects_for_folder()?;
        let folder = WorkspacePath::new(&folder).map_err(|error| self.wit_error(error))?;
        let (types, instance) = (self.services.types.clone(), self.instance);
        let may_write = |object_type: &str| {
            types.held_by(object_type, instance) && !SERVICE_WRITTEN_TYPES.contains(&object_type)
        };
        self.with_objects(service, |service| {
            service.delete_folder(&folder, &may_write)
        })
    }
}

/// The JSON object `text` holds, or why it isn't one.
fn json_object(text: &str) -> Result<serde_json::Map<String, serde_json::Value>, types::Error> {
    if text.trim().is_empty() {
        return Ok(serde_json::Map::new());
    }
    match serde_json::from_str(text) {
        Ok(serde_json::Value::Object(map)) => Ok(map),
        _ => Err(types::Error::Failed(
            "Properties must be a JSON object.".to_owned(),
        )),
    }
}

fn wit_object(object: ObjectRecord) -> objects::Object {
    objects::Object {
        id: object.id,
        object_type: object.object_type,
        title: object.title,
        path: object.path.as_str().to_owned(),
        body: object.body,
        properties: object.properties,
        revision: object.revision,
        created: object.created,
        updated: object.updated,
        problem: object.problem.map(wit_problem),
    }
}

fn wit_problem(problem: PropertyProblem) -> types::PropertyError {
    types::PropertyError {
        property: problem.property,
        code: problem.code,
    }
}

fn wit_error(error: ServiceError) -> types::Error {
    match error {
        ServiceError::UnsupportedPath => types::Error::UnsupportedPath,
        ServiceError::InvalidPath(path) => types::Error::InvalidPath(path),
        ServiceError::NotFound(what) => types::Error::NotFound(what),
        ServiceError::Failed(message) => types::Error::Failed(message),
        ServiceError::RevisionConflict(id) => types::Error::RevisionConflict(id),
        ServiceError::IdentityConflict(id) => types::Error::IdentityConflict(id),
        ServiceError::InvalidProperty(problem) => {
            types::Error::InvalidProperty(wit_problem(problem))
        }
        ServiceError::AlreadyExists(path) => types::Error::AlreadyExists(path),
    }
}

/// Why the plugin says it couldn't do what you did, as Noura tells apart.
fn service_error(error: types::Error) -> ServiceError {
    match error {
        types::Error::NotFound(what) => ServiceError::NotFound(what),
        types::Error::RevisionConflict(id) => ServiceError::RevisionConflict(id),
        types::Error::IdentityConflict(id) => ServiceError::IdentityConflict(id),
        other => ServiceError::Failed(format!("{other:?}")),
    }
}

/// A refused or failed network request as the plugin sees it. The web
/// access boundary's messages hold no raw system details.
fn network_error(error: CoreError) -> types::Error {
    match error.code.as_str() {
        "web_url_not_https"
        | "web_url_invalid"
        | "web_url_unsafe_host"
        | "web_host_not_allowed"
        | "web_redirect_limit_exceeded"
        | "web_redirect_invalid"
        | "web_header_invalid" => types::Error::NetworkRefused(error.message),
        _ => types::Error::Failed(error.message),
    }
}

/// The interfaces a plugin's component exports. Each is optional: a plugin
/// that doesn't export one registers nothing under it.
struct Exports {
    events: Option<events_export::Guest>,
    config_events: Option<config_events_export::Guest>,
    calendar_changes: Option<calendar_changes_export::Guest>,
    reminders: Option<reminders_export::Guest>,
    view: Option<view_export::Guest>,
    object_types: Option<types_export::Guest>,
    commands: Option<commands_export::Guest>,
    inbox: Option<inbox_export::Guest>,
    settings: Option<settings_export::Guest>,
    tools: Option<tools_export::Guest>,
}

/// Pre-resolved indices for each optional interface a plugin may export.
struct ExportIndices {
    events: Option<events_export::GuestIndices>,
    config_events: Option<config_events_export::GuestIndices>,
    calendar_changes: Option<calendar_changes_export::GuestIndices>,
    reminders: Option<reminders_export::GuestIndices>,
    view: Option<view_export::GuestIndices>,
    object_types: Option<types_export::GuestIndices>,
    commands: Option<commands_export::GuestIndices>,
    inbox: Option<inbox_export::GuestIndices>,
    settings: Option<settings_export::GuestIndices>,
    tools: Option<tools_export::GuestIndices>,
}

/// Resolves the indices of the exported interface `$name`: `None` when the
/// component doesn't export it, and an error when it exports it without one
/// of its functions or with the wrong types.
macro_rules! export_indices {
    ($module:ident, $name:literal, $pre:expr) => {
        if $pre.component().get_export_index(None, $name).is_some() {
            Some($module::GuestIndices::new($pre)?)
        } else {
            None
        }
    };
}

impl ExportIndices {
    fn new(pre: &InstancePre<HostState>) -> wasmtime::Result<Self> {
        Ok(Self {
            events: export_indices!(events_export, "noura:plugin/kernel-events@0.1.3", pre),
            config_events: export_indices!(
                config_events_export,
                "noura:plugin/config-events@0.1.3",
                pre
            ),
            calendar_changes: export_indices!(
                calendar_changes_export,
                "noura:plugin/calendar-changes@0.1.3",
                pre
            ),
            reminders: export_indices!(reminders_export, "noura:plugin/reminders@0.1.3", pre),
            view: export_indices!(view_export, "noura:plugin/view@0.1.3", pre),
            object_types: export_indices!(types_export, "noura:plugin/object-types@0.1.3", pre),
            commands: export_indices!(commands_export, "noura:plugin/commands@0.1.3", pre),
            inbox: export_indices!(inbox_export, "noura:plugin/inbox@0.1.3", pre),
            settings: export_indices!(settings_export, "noura:plugin/settings@0.1.3", pre),
            tools: export_indices!(tools_export, "noura:plugin/tools@0.1.3", pre),
        })
    }

    fn load(
        &self,
        store: &mut Store<HostState>,
        instance: &wasmtime::component::Instance,
    ) -> wasmtime::Result<Exports> {
        Ok(Exports {
            events: self
                .events
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            config_events: self
                .config_events
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            calendar_changes: self
                .calendar_changes
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            reminders: self
                .reminders
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            view: self
                .view
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            object_types: self
                .object_types
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            commands: self
                .commands
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            inbox: self
                .inbox
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            settings: self
                .settings
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
            tools: self
                .tools
                .as_ref()
                .map(|indices| indices.load(&mut *store, instance))
                .transpose()?,
        })
    }
}

/// A plugin component linked against Noura's host interfaces and ready to
/// instantiate into fresh stores without re-linking on every restart.
pub(crate) struct LinkedPlugin {
    pre: InstancePre<HostState>,
    indices: ExportIndices,
}

impl LinkedPlugin {
    /// Link `component` against every Noura host interface and stub foreign
    /// imports. This runs host-side work only and executes no guest code.
    pub(crate) fn new(engine: &Engine, component: &Component) -> Result<Self, PluginError> {
        let mut linker = Linker::new(engine);
        Plugin::add_to_linker::<HostState, HasSelf<HostState>>(&mut linker, |state| state)
            .map_err(|error| PluginError::Instantiate(format!("{error:?}")))?;
        trap_foreign_imports(&mut linker, component)
            .map_err(|error| PluginError::Instantiate(format!("{error:?}")))?;
        // Every import that isn't Noura's has an answer by now, so one that
        // doesn't link is a part of Noura's interface this version lacks.
        let pre = linker
            .instantiate_pre(component)
            .map_err(|error| PluginError::NeedsNewerNoura(format!("{error:?}")))?;
        let indices = ExportIndices::new(&pre)
            .map_err(|error| PluginError::Instantiate(format!("{error:?}")))?;
        Ok(Self { pre, indices })
    }
}

/// Makes imports the host doesn't provide, such as the WASI interfaces the
/// standard library pulls in for printing, trap when called. Noura's own
/// interfaces stay out: a plugin built against an earlier version links to
/// the version the host serves by the linker's semver rule, and a stub
/// under the plugin's version would stand in front of it.
pub fn trap_foreign_imports<T: 'static>(
    linker: &mut Linker<T>,
    component: &Component,
) -> wasmtime::Result<()> {
    let engine = component.engine();
    let plugin = component.component_type();
    for (name, import) in plugin.imports(engine) {
        if name.starts_with("wasi:random/") {
            random(&mut linker.root(), name, &import.ty, engine)?;
        } else if !name.starts_with("noura:plugin/") {
            trap(&mut linker.root(), name, &import.ty, engine)?;
        }
    }
    Ok(())
}

/// The most random bytes one call hands a plugin.
const MAX_RANDOM_BYTES: u64 = 1 << 20;

/// Serves the WASI random interfaces from the operating system's random
/// source, so a plugin's `HashMap` seeds itself and libraries such as
/// minijinja run. Noura hands out no other WASI interface; a function of
/// these it doesn't know traps like any other.
fn random<T: 'static>(
    linker: &mut LinkerInstance<'_, T>,
    name: &str,
    item: &ComponentItem,
    engine: &Engine,
) -> wasmtime::Result<()> {
    let ComponentItem::ComponentInstance(instance) = item else {
        return trap(linker, name, item, engine);
    };
    let mut inner = linker.instance(name)?;
    for (export, item) in instance.exports(engine) {
        match export {
            "insecure-seed" => inner.func_wrap("insecure-seed", |_, (): ()| {
                Ok(((rand::random::<u64>(), rand::random::<u64>()),))
            })?,
            "get-random-u64" | "get-insecure-random-u64" => {
                inner.func_wrap(export, |_, (): ()| Ok((rand::random::<u64>(),)))?;
            }
            "get-random-bytes" | "get-insecure-random-bytes" => {
                inner.func_wrap(export, |_, (length,): (u64,)| {
                    let length = length.min(MAX_RANDOM_BYTES) as usize;
                    let mut bytes = vec![0u8; length];
                    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut bytes);
                    Ok((bytes,))
                })?;
            }
            other => trap(&mut inner, other, &item.ty, engine)?,
        }
    }
    Ok(())
}

fn trap<T: 'static>(
    linker: &mut LinkerInstance<'_, T>,
    name: &str,
    item: &ComponentItem,
    engine: &Engine,
) -> wasmtime::Result<()> {
    match item {
        ComponentItem::ComponentFunc(_) => {
            let full = name.to_owned();
            linker.func_new(name, move |_, _, _, _| {
                wasmtime::bail!("the plugin called `{full}`, which Noura doesn't provide")
            })
        }
        ComponentItem::ComponentInstance(instance) => {
            let mut inner = linker.instance(name)?;
            for (export, item) in instance.exports(engine) {
                trap(&mut inner, export, &item.ty, engine)?;
            }
            Ok(())
        }
        ComponentItem::Resource(_) => {
            linker.resource(name, ResourceType::host::<()>(), |_, _| Ok(()))
        }
        _ => Ok(()),
    }
}

/// What registering one of a plugin's types gave: the type's name and
/// whether it is the plugin's now.
pub type Registration = (String, Result<(), TypeError>);

/// One store of a running plugin. Its [`HostState`] keeps the host's epoch
/// ticker running, so its call deadline holds after the host is dropped.
pub(crate) struct PluginInstance {
    store: Store<HostState>,
    exports: Exports,
    limits: Limits,
}

/// The running plugin a store belongs to: its ID, and the token that
/// holds the object types it registers.
pub(crate) struct Owner<'a> {
    pub(crate) plugin: &'a str,
    pub(crate) token: u64,
    pub(crate) reads: &'a Arc<Reads>,
}

impl PluginInstance {
    /// Start `linked` in a new store for `owner` that may use what `grants`
    /// holds. Host linking already completed in [`LinkedPlugin::new`], so
    /// the call deadline starts right before guest instantiation runs.
    #[allow(
        clippy::too_many_arguments,
        reason = "internal constructor taking the host's execution parameters"
    )]
    pub(crate) fn start(
        linked: &LinkedPlugin,
        engine: &Engine,
        epochs: &Arc<EpochTicker>,
        limits: Limits,
        start_deadline: Duration,
        owner: Owner,
        grants: Grants,
        services: Services,
    ) -> Result<Self, PluginError> {
        let start_limits = Limits {
            call_deadline: start_deadline,
            ..limits
        };
        let state = HostState {
            limiter: StoreLimiter::new(limits.memory_bytes),
            grants,
            services,
            chain: Vec::new(),
            epochs: Arc::clone(epochs),
            clock: Clock::start(start_limits, epochs.elapsed()),
            plugin: owner.plugin.to_owned(),
            instance: owner.token,
            reads: owner.reads.clone(),
            lists: None,
            icons: HashMap::new(),
            controls: crate::ViewControls::default(),
            graph: None,
            redraw_after: None,
            reported: None,
        };
        let mut store = Store::new(engine, state);
        store.limiter(|state| &mut state.limiter);
        // The deadline counts the plugin's own work: when it passes, time
        // spent waiting for the network or another plugin buys more ticks.
        store.epoch_deadline_callback(|mut store| {
            let state = store.data_mut();
            let elapsed = state.epochs.elapsed().saturating_sub(state.clock.started);
            match state.clock.at(elapsed) {
                Err(limit) => {
                    state.clock.passed = Some(limit);
                    Ok(UpdateDeadline::Interrupt)
                }
                Ok(left) => Ok(UpdateDeadline::Continue(deadline_ticks(left))),
            }
        });
        // Start the guest deadline right before guest instantiation runs,
        // using the dedicated one-time startup budget.
        let started = Instant::now();
        store.data_mut().clock = Clock::start(start_limits, epochs.elapsed());
        store.set_epoch_deadline(deadline_ticks(start_deadline));
        let exports = (|| -> wasmtime::Result<Exports> {
            let instance = linked.pre.instantiate(&mut store)?;
            linked.indices.load(&mut store, &instance)
        })()
        .map_err(|error| {
            let mapped = failure(&store, &error, PluginError::Instantiate);
            tracing::warn!(
                plugin = %owner.plugin,
                took = ?started.elapsed(),
                error = %mapped,
                "plugin instantiation failed"
            );
            mapped
        })?;
        let took = started.elapsed();
        if took >= Duration::from_millis(500) {
            tracing::warn!(plugin = %owner.plugin, ?took, "slow plugin instantiation");
        } else {
            tracing::info!(plugin = %owner.plugin, ?took, "instantiated plugin");
        }
        Ok(Self {
            store,
            exports,
            limits,
        })
    }

    /// Start a call made on behalf of `chain`, the plugins waiting for it:
    /// a fresh deadline, and no memory-cap refusal left from an earlier
    /// call, so a failure reports its own cause.
    pub(crate) fn begin(&mut self, chain: Vec<String>) {
        let state = self.store.data_mut();
        state.chain = chain;
        state.clock = Clock::start(self.limits, state.epochs.elapsed());
        state.limiter.cap_hit = false;
        state.reported = None;
        self.store
            .set_epoch_deadline(deadline_ticks(self.limits.call_deadline));
    }

    /// Answer the plugin's lists from `lists`, and keep the lists it reads
    /// there, until [`Self::take_lists`].
    pub(crate) fn lend_lists(&mut self, lists: Lists) {
        self.store.data_mut().lists = Some(lists);
    }

    /// The lists lent with [`Self::lend_lists`], with the ones the plugin
    /// read since.
    pub(crate) fn take_lists(&mut self) -> Lists {
        self.store.data_mut().lists.take().unwrap_or_default()
    }

    /// What `render` draws, with the icons the plugin gives its buttons
    /// meanwhile, the graph it draws and the next draw it asks for.
    pub(crate) fn drawn(
        &mut self,
        render: impl FnOnce(&mut Self) -> Result<Vec<Node>, PluginError>,
    ) -> Result<Drawn, PluginError> {
        let state = self.store.data_mut();
        state.icons.clear();
        state.controls = crate::ViewControls::default();
        state.graph = None;
        state.redraw_after = None;
        let nodes = render(self)?;
        let state = self.store.data_mut();
        Ok(Drawn {
            nodes,
            icons: std::mem::take(&mut state.icons),
            controls: std::mem::take(&mut state.controls),
            graph: state.graph.take(),
            redraw_after: state.redraw_after.take(),
            changeable: HashSet::new(),
        })
    }

    /// The entries you can move in the calendar grids among `nodes`, which
    /// the plugin drew on its page `page`, by node ID. A plugin that
    /// doesn't export `calendar-changes` has none.
    pub(crate) fn changeable_entries(
        &mut self,
        page: &str,
        nodes: &[Node],
    ) -> Result<HashSet<String>, PluginError> {
        let Some(changes) = self.exports.calendar_changes.clone() else {
            return Ok(HashSet::new());
        };
        let mut entries = HashSet::new();
        for grid in nodes {
            if !matches!(grid.kind, NodeKind::Calendar(_)) {
                continue;
            }
            let named = changes
                .call_changeable(&mut self.store, page, &grid.id)
                .map_err(|error| self.failed(&error))?;
            // A name of another grid's entry counts for none.
            let named: HashSet<String> = named.into_iter().collect();
            entries.extend(
                grid.children
                    .iter()
                    .filter_map(|&child| nodes.get(child as usize))
                    .filter(|entry| named.contains(&entry.id))
                    .map(|entry| entry.id.clone()),
            );
        }
        Ok(entries)
    }

    /// Tell the plugin you moved an entry of a calendar grid on its page
    /// `page`. The inner error is the plugin's own answer.
    pub(crate) fn change_entry(
        &mut self,
        page: &str,
        change: &EntryChange,
    ) -> Result<Result<(), ServiceError>, PluginError> {
        self.needs("views")?;
        let changes = self
            .exports
            .calendar_changes
            .clone()
            .ok_or(PluginError::NotExported {
                interface: "noura:plugin/calendar-changes",
            })?;
        changes
            .call_changed(&mut self.store, page, change)
            .map(|answer| answer.map_err(service_error))
            .map_err(|error| self.failed(&error))
    }

    /// Every reminder the plugin schedules in `[from, to)`. Returns empty when
    /// the plugin doesn't hold `reminders` or doesn't export the interface.
    pub(crate) fn upcoming_reminders(
        &mut self,
        from: &str,
        to: &str,
    ) -> Result<Vec<Reminder>, PluginError> {
        if !self.store.data().holds("reminders") {
            return Ok(Vec::new());
        }
        let Some(reminders) = self.exports.reminders.clone() else {
            return Ok(Vec::new());
        };
        reminders
            .call_upcoming(&mut self.store, from, to)
            .map_err(|error| self.failed(&error))
    }

    /// Tell the plugin you clicked a reminder notification or one of its actions.
    pub(crate) fn reminder_acted(
        &mut self,
        id: &str,
        object: &str,
        action: Option<&str>,
    ) -> Result<(), PluginError> {
        self.needs("reminders")?;
        let reminders = self
            .exports
            .reminders
            .clone()
            .ok_or(PluginError::NotExported {
                interface: "noura:plugin/reminders",
            })?;
        reminders
            .call_acted(&mut self.store, id, object, action)
            .map_err(|error| self.failed(&error))
    }

    /// Fails unless the plugin holds `capability`.
    fn needs(&self, capability: &'static str) -> Result<(), PluginError> {
        if self.store.data().holds(capability) {
            Ok(())
        } else {
            Err(PluginError::CapabilityNotDeclared { capability })
        }
    }

    fn failed(&self, error: &wasmtime::Error) -> PluginError {
        failure(&self.store, error, PluginError::Call)
    }

    fn view(&self) -> Result<view_export::Guest, PluginError> {
        self.needs("views")?;
        self.exports.view.clone().ok_or(PluginError::NotExported {
            interface: "noura:plugin/view",
        })
    }

    fn commands_export(&self) -> Result<commands_export::Guest, PluginError> {
        self.needs("commands")?;
        self.exports
            .commands
            .clone()
            .ok_or(PluginError::NotExported {
                interface: "noura:plugin/commands",
            })
    }

    fn inbox(&self) -> Result<inbox_export::Guest, PluginError> {
        self.needs("inbox-sections")?;
        self.exports.inbox.clone().ok_or(PluginError::NotExported {
            interface: "noura:plugin/inbox",
        })
    }

    fn settings(&self) -> Result<settings_export::Guest, PluginError> {
        self.needs("settings")?;
        self.exports
            .settings
            .clone()
            .ok_or(PluginError::NotExported {
                interface: "noura:plugin/settings",
            })
    }

    /// Hand the plugin `event`, when it holds the capability the event
    /// needs: `global-shortcuts` for a shortcut, `menu-bar-items` for a
    /// menu entry, `notifications` for a notification and `speech` for
    /// the microphone and recordings.
    pub(crate) fn handle_kernel_event(&mut self, event: &KernelEvent) -> Result<(), PluginError> {
        self.needs(match event {
            KernelEvent::ShortcutPressed(_) | KernelEvent::ShortcutReleased(_) => {
                "global-shortcuts"
            }
            KernelEvent::MenuItemChosen(_) => "menu-bar-items",
            KernelEvent::NotificationChosen(_) => "notifications",
            KernelEvent::MicrophoneInUse(_)
            | KernelEvent::MicrophoneFree
            | KernelEvent::RecordingChanged(_) => "speech",
            KernelEvent::RunOpened(_) => "ai",
        })?;
        let events = self
            .exports
            .events
            .clone()
            .ok_or(PluginError::NotExported {
                interface: "noura:plugin/kernel-events",
            })?;
        events
            .call_handle_kernel_event(&mut self.store, event)
            .map_err(|error| self.failed(&error))
    }

    /// Tell the plugin its settings in `scope` changed from outside it. A
    /// plugin that doesn't export `config-events` hears nothing.
    pub(crate) fn config_changed(&mut self, scope: ConfigScope) -> Result<(), PluginError> {
        let Some(events) = self.exports.config_events.clone() else {
            return Ok(());
        };
        events
            .call_config_changed(&mut self.store, scope)
            .map_err(|error| self.failed(&error))
    }

    fn tools_export(&self) -> Result<tools_export::Guest, PluginError> {
        self.needs("tools")?;
        self.exports.tools.clone().ok_or(PluginError::NotExported {
            interface: "noura:plugin/tools",
        })
    }

    pub(crate) fn pages(&mut self) -> Result<Vec<Page>, PluginError> {
        let view = self.view()?;
        view.call_pages(&mut self.store)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn render(&mut self, page: &str) -> Result<Vec<Node>, PluginError> {
        let view = self.view()?;
        view.call_render(&mut self.store, page)
            .map_err(|error| self.failed(&error))
    }

    /// The nodes of the section the page `page` adds to the sidebar.
    pub(crate) fn render_sidebar(&mut self, page: &str) -> Result<Vec<Node>, PluginError> {
        let view = self.view()?;
        view.call_sidebar(&mut self.store, page)
            .map_err(|error| self.failed(&error))
    }

    /// Rows `start` up to `start + count` of the virtual list `node` in a
    /// page's view, as the plugin returned them.
    pub(crate) fn rows(
        &mut self,
        page: &str,
        node: &str,
        start: u32,
        count: u32,
    ) -> Result<Vec<VirtualRow>, PluginError> {
        let view = self.view()?;
        view.call_rows(&mut self.store, page, node, start, count)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn handle_event(&mut self, page: &str, event: &Event) -> Result<(), PluginError> {
        let view = self.view()?;
        view.call_handle_event(&mut self.store, page, event)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn commands(&mut self) -> Result<Vec<Command>, PluginError> {
        let commands = self.commands_export()?;
        commands
            .call_commands(&mut self.store)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn run_command(
        &mut self,
        id: &str,
        input: &str,
    ) -> Result<Result<String, String>, PluginError> {
        let commands = self.commands_export()?;
        commands
            .call_run(&mut self.store, id, input)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn inbox_sections(&mut self) -> Result<Vec<InboxSection>, PluginError> {
        let inbox = self.inbox()?;
        inbox
            .call_sections(&mut self.store)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn render_inbox_section(&mut self, section: &str) -> Result<Vec<Node>, PluginError> {
        let inbox = self.inbox()?;
        inbox
            .call_render_section(&mut self.store, section)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn handle_inbox_event(
        &mut self,
        section: &str,
        event: &Event,
    ) -> Result<(), PluginError> {
        let inbox = self.inbox()?;
        inbox
            .call_handle_section_event(&mut self.store, section, event)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn settings_page(&mut self) -> Result<Option<String>, PluginError> {
        let settings = self.settings()?;
        settings
            .call_page(&mut self.store)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn render_settings(&mut self) -> Result<Vec<Node>, PluginError> {
        let settings = self.settings()?;
        settings
            .call_render_settings(&mut self.store)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn handle_settings_event(&mut self, event: &Event) -> Result<(), PluginError> {
        let settings = self.settings()?;
        settings
            .call_handle_settings_event(&mut self.store, event)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn tools(&mut self) -> Result<Vec<Tool>, PluginError> {
        let tools = self.tools_export()?;
        tools
            .call_tools(&mut self.store)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn call_tool(
        &mut self,
        name: &str,
        arguments: &str,
        key: Option<&str>,
    ) -> Result<Result<String, String>, PluginError> {
        let tools = self.tools_export()?;
        tools
            .call_call_tool(&mut self.store, name, arguments, key)
            .map_err(|error| self.failed(&error))
    }

    /// Ask the plugin for its object types and register each one in the
    /// workspace's registry for its running plugin. Each type comes back
    /// with whether it registered: the kernel's own types, a type another
    /// plugin holds and an invalid schema each fail with a structured
    /// error, and the other types register all the same.
    pub(crate) fn register_object_types(&mut self) -> Result<Vec<Registration>, PluginError> {
        let export = self.object_types_export()?;
        let declared = export
            .call_types(&mut self.store)
            .map_err(|error| self.failed(&error))?;
        let state = self.store.data();
        Ok(declared
            .into_iter()
            .map(|declared| {
                let checked = state
                    .services
                    .only_types
                    .as_ref()
                    .is_none_or(|types| types.contains(&declared.name));
                let registered = if checked {
                    state.services.types.register(
                        &state.plugin,
                        state.instance,
                        &declared.name,
                        &declared.schema,
                    )
                } else {
                    Err(TypeError::NotListedBefore {
                        object_type: declared.name.clone(),
                    })
                };
                (declared.name, registered)
            })
            .collect())
    }

    /// The names of the object types the plugin lists.
    pub(crate) fn listed_object_types(&mut self) -> Result<Vec<String>, PluginError> {
        let export = self.object_types_export()?;
        let declared = export
            .call_types(&mut self.store)
            .map_err(|error| self.failed(&error))?;
        Ok(declared.into_iter().map(|declared| declared.name).collect())
    }

    pub(crate) fn render_panel(&mut self, object: &str) -> Result<Vec<Node>, PluginError> {
        let export = self.object_types_export()?;
        export
            .call_render_panel(&mut self.store, object)
            .map_err(|error| self.failed(&error))
    }

    pub(crate) fn handle_panel_event(
        &mut self,
        object: &str,
        event: &Event,
    ) -> Result<(), PluginError> {
        let export = self.object_types_export()?;
        export
            .call_handle_panel_event(&mut self.store, object, event)
            .map_err(|error| self.failed(&error))
    }

    fn object_types_export(&self) -> Result<types_export::Guest, PluginError> {
        self.needs(OBJECT_TYPES)?;
        self.exports
            .object_types
            .clone()
            .ok_or(PluginError::NotExported {
                interface: "noura:plugin/object-types",
            })
    }
}

fn failure(
    store: &Store<HostState>,
    error: &wasmtime::Error,
    other: fn(String) -> PluginError,
) -> PluginError {
    let clock = store.data().clock;
    match Failure::of(&store.data().limiter, error) {
        Failure::Deadline => PluginError::Deadline {
            deadline: clock.passed.unwrap_or(clock.deadline),
        },
        Failure::MemoryCap { cap_bytes } => PluginError::MemoryCap { cap_bytes },
        Failure::Other(message) => match &store.data().reported {
            Some(reported) => PluginError::Reported(reported.clone()),
            None => other(message),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::TickerClock;
    use std::time::Instant;

    fn clock() -> Clock {
        Clock {
            started: Duration::ZERO,
            waited: Duration::from_millis(50),
            deadline: Duration::from_millis(200),
            max_time: Duration::from_millis(1_000),
            passed: None,
        }
    }

    #[test]
    fn linked_plugin_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<LinkedPlugin>();
    }

    /// The deadline check works from one reading of the clock: a call that
    /// reaches its deadline, or runs past it before the check reads the
    /// time, ends at its deadline instead of subtracting past zero.
    #[test]
    fn a_call_at_or_past_its_deadline_ends_there() {
        let clock = clock();
        let ms = Duration::from_millis;
        assert_eq!(clock.at(ms(0)), Ok(ms(200)));
        // Waiting for the network or another plugin doesn't count.
        assert_eq!(clock.at(ms(249)), Ok(ms(1)));
        assert_eq!(clock.at(ms(250)), Err(ms(200)));
        assert_eq!(clock.at(ms(251)), Err(ms(200)));
        assert_eq!(clock.at(Duration::MAX), Err(ms(200)));
    }

    /// Past the whole call's limit, a call ends there even with its own
    /// work's time left.
    #[test]
    fn a_call_that_waits_past_its_whole_limit_ends_there() {
        let mut clock = clock();
        clock.waited = Duration::from_millis(950);
        let ms = Duration::from_millis;
        assert_eq!(clock.at(ms(999)), Ok(ms(151)));
        assert_eq!(clock.at(ms(1_000)), Err(ms(1_000)));
    }

    /// A long OS suspension while a call is running (or waiting) does not
    /// charge suspended wall-clock time against `call_deadline` or
    /// `max_call_time`.
    #[test]
    fn os_suspension_does_not_trip_call_deadline_or_max_time() {
        let origin = Instant::now();
        let mut ticker = TickerClock::new(origin);
        let limits = Limits {
            call_deadline: Duration::from_secs(1),
            max_call_time: Duration::from_secs(10),
            ..Limits::default()
        };
        let mut clock = Clock::start(limits, ticker.now(origin));

        // 100 ms of real work before the OS suspends the process.
        for i in 1..=10 {
            ticker.tick(origin + Duration::from_millis(i * 10));
        }
        let suspended_at = origin + Duration::from_millis(100);
        // Simulate a 30-minute background suspension.
        let resumed_at = suspended_at + Duration::from_secs(1800);
        ticker.tick(resumed_at);

        let elapsed = ticker.now(resumed_at).saturating_sub(clock.started);
        assert!(
            clock.at(elapsed).is_ok(),
            "suspended call should keep running: elapsed={elapsed:?}"
        );

        // Also when suspended during a host wait, `waited` and `elapsed`
        // stay consistent and never trip `max_call_time`.
        let wait_start = ticker.now(resumed_at);
        let after_second_suspend = resumed_at + Duration::from_secs(1800);
        ticker.tick(after_second_suspend);
        clock.waited += ticker.now(after_second_suspend).saturating_sub(wait_start);
        let elapsed = ticker
            .now(after_second_suspend)
            .saturating_sub(clock.started);
        assert!(
            clock.at(elapsed).is_ok(),
            "suspended wait should not trip max_call_time: elapsed={elapsed:?}"
        );
    }
}
