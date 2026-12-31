//! Runs plugins in Wasmtime and enforces the capabilities each one declares.
//!
//! A plugin is a folder holding a manifest, `plugin.toml`, and a
//! WebAssembly component built against `noura:plugin`, whose WIT lives in
//! `plugin-sdk`, or a release archive holding the same two files, which
//! [`Releases`] downloads from a release on GitHub. [`PluginHost`] reads
//! such a folder or [`Archive`], compiles the component on this device and
//! keeps it in its library, and starts each
//! plugin as a [`RunningPlugin`] with the capabilities you approved. Each
//! call runs in the plugin's own store, under a memory cap and a deadline.
//! The services behind the capability interfaces, such as
//! [`WorkspaceReads`] and `local-core`'s web access boundary, come from the
//! app, and a [`Router`] carries one plugin's command calls to another.
//! Object types that plugins register go in one [`ObjectTypes`] registry
//! per workspace.

mod archive;
mod error;
#[cfg(feature = "test-hooks")]
pub mod fake_github;
mod graph;
mod host;
mod instance;
mod manifest;
mod memory;
mod object_types;
mod pinned;
mod reads;
mod release;
mod running;
mod runtime;
mod services;
mod slow_work;
mod view;

pub use archive::{ARCHIVE_SUFFIX, Archive};
pub use error::{InstallError, InstallErrorCode};
pub use graph::{LinkGraph, LinkedFile, MAX_DOTS, MAX_KINDS, MAX_LINES};
pub use host::{
    Candidate, CodeSource, FolderStamp, LoadedPlugin, MAX_BUILT_COMPONENT_BYTES, PluginHost, Staged,
};
pub use instance::{
    Activity, ActivityState, AiAttachment, AiAttachmentKind, AiChangeKind, AiChat, AiChatRun,
    AiEffort, AiEffortLevel, AiFailure, AiFileChange, AiFlowAnswer, AiFlowItem, AiFlowStep,
    AiFlowSteps, AiMessage, AiMessageKind, AiMessageStatus, AiModel, AiModelLevels, AiOrb,
    AiOrbChanges, AiOrbRun, AiOrbRunStatus, AiOrbStart, AiOrbState, AiOrbsHome, AiPlace,
    AiPlanItem, AiPlanState, AiProvider, AiRequest, AiRetention, AiRun, AiRunAuthor, AiRunMessage,
    AiRunRow, AiRunStatus, AiRunStep, AiRunView, AiScheduleRow, AiSource, AiStepIcon, AiStepState,
    AiSuggestion, AiThreadItem, AiToolCall, AiToolDefinition, AiToolResult, AiWebPage, AiWebResult,
    Avatar, ButtonIcon, Calendar, CalendarEntry, CalendarMode, Check, ChipIcon, Choice, Color,
    Column, ColumnPress, Command, Composer, DatePicker, Editable, EditableStyle, EmptyState,
    EntryChange, Event, Field, Form, GroupedPicker, GroupedPickerOption, Heading, HeadingLevel,
    HostKind, Icon, InboxSection, Input, Item, ItemIcon, ItemList, ItemStatus, LinkRow, MenuItem,
    Message, MessageAuthor, Move, NameField, Naming, Node, NodeKind, ObjectType, Page, Picker,
    PickerOption, PickerSection, Pill, Placement, PluginError, Popover, Registration, Reminder,
    ReminderAction, Section, Services, SettingsSection, SidePanel, SortOrder, Submission, Table,
    Target, Tool, ToolEffect, ToolIdempotency, Value, VirtualList, VirtualRow,
};
pub use instance::{
    AiCompletion, AiCompletionRequest, ConfigError, ConfigScope, Dot, DotKind, KernelEvent,
    MenuBarEntry, MenuBarEntryKind, MicrophoneUse, Notification, NotificationAction,
    NotificationChoice, PasteMethod, Picture, Recording, RecordingOptions, RecordingOutcome,
    RecordingSignals, RecordingState, RunOpening, ShortcutEvent, ShortcutState, SignalPosition,
    SpeechChannel, SpeechMicrophone, SpeechModel, SpeechPreferences, SpeechSegment, SpeechSource,
};
pub use instance::{check_openable, trap_foreign_imports};
pub use manifest::{
    Capability, EventDeclaration, Grant, INTERFACE_VERSIONS, KERNEL_PLUGIN_ID, MANIFEST_FILE,
    MAX_TOOL_WORD_CHARS, MODIFIERS, ManifestLocale, NAMED_KEYS, PageIcon, Platform, PluginManifest,
    ShortcutDeclaration, TitleEntry, ToolLocale, ToolWord, is_bare_modifier, keys_from_label,
    keys_label, keys_label_on, read_manifest, valid_command_id, valid_keys, valid_plugin_id,
    valid_tool_name,
};
pub use memory::{process_memory, release_free_memory};
pub use object_types::{KERNEL_TYPES, ObjectTypes, PLUGIN_TYPES, SERVICE_WRITTEN_TYPES, TypeError};
pub use pinned::PinnedArchive;
pub use reads::{ChangedFile, Reads};
pub use release::{MAX_ARCHIVE_BYTES, Release, ReleaseUrl, Releases};
pub use running::{
    CalledListener, FAILURE_WINDOW, Health, MAX_FAILURES, Router, RunningPlugin, Surface,
};
pub use runtime::{Backend, Limits, StoreLimiter, wasmtime_config};
pub use services::{
    AiChats, ClockReading, DeviceClock, DeviceLocale, Entry, EntryKind, FileRead, Listed,
    MenuBarService, Navigation, NewObject, NotificationService, ObjectChanges, ObjectRead,
    ObjectRecord, PasteService, PluginConfig, PluginEvents, PropertyProblem,
    RecordingSignalsService, ServiceError, ShortcutService, SpeechService, WorkspaceObjects,
    WorkspacePath, WorkspaceReads,
};
pub use slow_work::NoSlowWork;
#[cfg(feature = "test-hooks")]
pub use slow_work::slow_work_on_this_thread;
pub use view::{
    ChipStyle, Drawn, MAX_DEPTH, MAX_NODES, MAX_PICKER_OPTIONS, MAX_ROWS, View, ViewControls,
    ViewError, ViewKind, ViewNode, check_rows,
};
