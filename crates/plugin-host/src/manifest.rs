//! A plugin's manifest, `plugin.toml` in the plugin's folder: its ID,
//! version, interface version, entry component, capabilities and
//! platforms.

use std::{
    collections::BTreeMap,
    ops::Range,
    path::{Component, Path},
};

use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::{InstallError, InstallErrorCode};

/// The manifest's file name inside a plugin's folder.
pub const MANIFEST_FILE: &str = "plugin.toml";

/// The `noura:plugin` interface versions this host runs, oldest first. The
/// last is the one plugin-sdk's WIT declares; the linker answers a plugin
/// built against an earlier 0.1.x from it.
pub const INTERFACE_VERSIONS: [&str; 4] = ["0.1.0", "0.1.1", "0.1.2", "0.1.3"];

/// The largest manifest the host reads.
pub(crate) const MAX_MANIFEST_BYTES: u64 = 64 << 10;

/// The longest plugin ID, as the workspace manifest's enabled plugins list
/// allows it.
const MAX_ID_LENGTH: usize = 64;

/// The longest display name.
const MAX_NAME_LENGTH: usize = 80;

/// The longest manifest description.
const MAX_DESCRIPTION_LENGTH: usize = 240;

/// The longest `[i18n.<lang>]` language key.
const MAX_LANG_KEY_LENGTH: usize = 16;

/// What a plugin's manifest declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginManifest {
    /// Lowercase letters, digits and hyphens, starting with a letter. The
    /// workspace manifest's enabled plugins list names plugins by it.
    pub id: String,
    /// The name people see.
    pub name: String,
    /// Optional short description of the plugin.
    pub description: Option<String>,
    /// The icon its pages show in the rail and in menus, or none for the
    /// first letter of their titles.
    pub icon: Option<PageIcon>,
    pub version: semver::Version,
    /// The `noura:plugin` version the plugin was built against.
    pub interface_version: semver::Version,
    /// The entry component's path inside the plugin's folder, with `/`
    /// between its parts.
    pub entry: String,
    pub platforms: Vec<Platform>,
    /// Every capability the plugin may use, in the order the manifest
    /// lists them.
    pub capabilities: Vec<Capability>,
    /// The words each tool of the plugin's `tools` capability shows while
    /// it asks, runs and finishes, by tool name.
    pub tool_words: BTreeMap<String, ToolWord>,
    /// Optional localized strings keyed by lowercase BCP 47 language code
    /// (such as `"fr"` or `"es"`).
    pub i18n: BTreeMap<String, ManifestLocale>,
}

/// An icon of Noura's that a manifest can name for its plugin. Those of the
/// pages Noura ships aren't among them, so no plugin's page passes for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageIcon {
    Book,
    Calculator,
    Chart,
    Clock,
    Done,
    Folder,
    Heart,
    Image,
    Link,
    Moon,
    Note,
    Person,
    Star,
    Sun,
}

impl PageIcon {
    /// Every icon, by name.
    pub const ALL: [Self; 14] = [
        Self::Book,
        Self::Calculator,
        Self::Chart,
        Self::Clock,
        Self::Done,
        Self::Folder,
        Self::Heart,
        Self::Image,
        Self::Link,
        Self::Moon,
        Self::Note,
        Self::Person,
        Self::Star,
        Self::Sun,
    ];

    /// The name a manifest gives it by.
    pub fn name(self) -> &'static str {
        match self {
            Self::Book => "book",
            Self::Calculator => "calculator",
            Self::Chart => "chart",
            Self::Clock => "clock",
            Self::Done => "done",
            Self::Folder => "folder",
            Self::Heart => "heart",
            Self::Image => "image",
            Self::Link => "link",
            Self::Moon => "moon",
            Self::Note => "note",
            Self::Person => "person",
            Self::Star => "star",
            Self::Sun => "sun",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|icon| icon.name() == name)
    }
}

/// Localized strings for a single language under `[i18n.<lang>]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestLocale {
    /// Localized display name for the plugin.
    #[serde(default)]
    pub name: Option<String>,
    /// Localized description for the plugin.
    #[serde(default)]
    pub description: Option<String>,
    /// Localized shortcut titles keyed by shortcut ID.
    #[serde(default)]
    pub shortcuts: BTreeMap<String, TitleEntry>,
    /// Localized event titles keyed by event ID.
    #[serde(default)]
    pub events: BTreeMap<String, TitleEntry>,
    /// Localized tool wording keyed by tool name.
    #[serde(default)]
    pub tools: BTreeMap<String, ToolLocale>,
}

/// A localized title entry (for a shortcut or event).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TitleEntry {
    pub title: String,
}

/// Localized entries for a single tool under `[i18n.<lang>.tools.<name>]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolLocale {
    #[serde(default)]
    pub words: ToolWord,
}

/// The words a plugin's manifest gives for one of its tools: what an
/// approval asks with, what a run step reads while it runs and once it
/// finished. Each is 1 to 60 characters on one line.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolWord {
    /// What an approval asks with, such as `Send an email to {to}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    /// What a run step reads while the call runs, such as `Sending an
    /// email`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// What a run step reads once the call ended, such as `Sent an
    /// email`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<String>,
}

/// The longest a manifest's tool word runs, in characters.
pub const MAX_TOOL_WORD_CHARS: usize = 60;

/// Where a plugin runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Platform {
    Desktop,
    Mobile,
    Web,
}

impl Platform {
    /// The platform this build runs on: mobile on iOS and Android, desktop
    /// everywhere else.
    pub fn current() -> Self {
        if cfg!(any(target_os = "ios", target_os = "android")) {
            Self::Mobile
        } else {
            Self::Desktop
        }
    }
}

/// A capability a plugin declares and you approve.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "kebab-case")]
pub enum Capability {
    /// Read the workspace's files, folders and objects.
    WorkspaceRead,
    /// Add pages to the rail and draw panels in them.
    Views,
    /// Register object types with a properties panel, and create, change,
    /// move and delete objects of those types.
    ObjectTypes,
    /// Connect to these hosts.
    Network { hosts: Vec<String> },
    /// Add commands to the command palette and offer them to other
    /// plugins, and run these commands of other plugins: a plugin's ID for
    /// every command it offers, or `plugin/command` for one.
    Commands {
        #[serde(default)]
        targets: Vec<String>,
    },
    /// Add sections to the Files page.
    InboxSections,
    /// Add a page to Settings.
    Settings,
    /// Offer tools that AI assistants call through MCP and in Noura's
    /// chats. `read_only` names the tools that only read the workspace,
    /// which run in a chat without asking once you approve each one. A
    /// tool it doesn't name, or that you didn't approve, counts as one that
    /// changes the workspace and asks. An update that names a new one
    /// waits for your approval.
    Tools {
        #[serde(default, rename = "read-only", skip_serializing_if = "Vec::is_empty")]
        read_only: Vec<String>,
    },
    /// Send chats and prompts to the AI providers you set up, and keep the
    /// chats in the workspace.
    Ai,
    /// Record the microphone and system audio and turn speech into text
    /// with models on this device.
    Speech,
    /// Answer these keyboard shortcuts anywhere on the computer, even
    /// while Noura's windows are closed.
    GlobalShortcuts {
        #[serde(default)]
        shortcuts: Vec<ShortcutDeclaration>,
    },
    /// Paste text into the app you're typing in.
    Paste,
    /// Add items to Noura's menu bar or tray menu.
    MenuBarItems,
    /// Show notifications in the system's notification center.
    Notifications,
    /// Schedule reminders for dated objects.
    Reminders,
    /// Tell Noura when these events happen, so the Orbs whose triggers
    /// name them start.
    Events {
        #[serde(default)]
        events: Vec<EventDeclaration>,
    },
}

/// An event a plugin declares under `events`. An Orb's trigger names it
/// as `<plugin>.<id>`, such as `transcription.finished`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventDeclaration {
    /// Lowercase letters, digits and hyphens, unique within the plugin.
    pub id: String,
    /// What happened, as the trigger list shows it, such as
    /// `Transcription ends`.
    pub title: String,
}

/// The plugin ID that names Noura's own tools, such as `noura__remember`
/// for Orbs. No plugin may take it.
pub const KERNEL_PLUGIN_ID: &str = "noura";

/// A keyboard shortcut a plugin declares under `global-shortcuts`. You can
/// change its keys in Settings; the declaration gives the first ones.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShortcutDeclaration {
    /// Lowercase letters, digits and hyphens, unique within the plugin.
    /// Events name the shortcut by it.
    pub id: String,
    /// What the shortcut does, as Settings lists it, such as `Dictation`.
    pub title: String,
    /// The keys it starts with, such as `Alt+Space`: modifiers among
    /// `Ctrl`, `Alt`, `Shift` and `Cmd`, joined by `+`, then one key.
    pub keys: String,
    /// The keys it starts with on macOS, when they differ from `keys`.
    #[serde(
        default,
        rename = "macos-keys",
        skip_serializing_if = "Option::is_none"
    )]
    pub macos_keys: Option<String>,
    /// The keys it starts with on Windows, when they differ from `keys`.
    #[serde(
        default,
        rename = "windows-keys",
        skip_serializing_if = "Option::is_none"
    )]
    pub windows_keys: Option<String>,
    /// The keys it starts with on Linux, when they differ from `keys`.
    #[serde(
        default,
        rename = "linux-keys",
        skip_serializing_if = "Option::is_none"
    )]
    pub linux_keys: Option<String>,
}

impl ShortcutDeclaration {
    /// The keys it starts with on this computer's system.
    pub fn keys_here(&self) -> &str {
        let here = if cfg!(target_os = "macos") {
            &self.macos_keys
        } else if cfg!(target_os = "windows") {
            &self.windows_keys
        } else {
            &self.linux_keys
        };
        here.as_deref().unwrap_or(&self.keys)
    }
}

/// One thing you approved for a plugin that you can revoke on its own: a
/// capability, or one host, command target or read-only tool of one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Grant {
    /// A whole capability, by the name the manifest uses.
    Capability(String),
    /// One host of the `network` capability.
    Host(String),
    /// One target of the `commands` capability.
    Target(String),
    /// One tool the `tools` capability lists under `read-only`, which runs
    /// in a chat without asking.
    ReadOnly(String),
}

impl Capability {
    /// The name the manifest and errors use for it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::WorkspaceRead => "workspace-read",
            Self::Views => "views",
            Self::ObjectTypes => "object-types",
            Self::Network { .. } => "network",
            Self::Commands { .. } => "commands",
            Self::InboxSections => "inbox-sections",
            Self::Settings => "settings",
            Self::Tools { .. } => "tools",
            Self::Ai => "ai",
            Self::Speech => "speech",
            Self::GlobalShortcuts { .. } => "global-shortcuts",
            Self::Paste => "paste",
            Self::MenuBarItems => "menu-bar-items",
            Self::Notifications => "notifications",
            Self::Reminders => "reminders",
            Self::Events { .. } => "events",
        }
    }

    /// Whether this capability is only available on desktop platforms.
    pub fn is_desktop_only(&self) -> bool {
        matches!(
            self,
            Self::GlobalShortcuts { .. } | Self::Paste | Self::MenuBarItems
        )
    }

    /// What approving it lets the plugin do, in plain words.
    pub fn description(&self) -> String {
        self.grants()
            .into_iter()
            .map(|(_, description)| description)
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// What you approve with it, one grant at a time: each host and each
    /// command target on its own, each with what it lets the plugin do.
    pub fn grants(&self) -> Vec<(Grant, String)> {
        let whole = |description: &str| {
            vec![(
                Grant::Capability(self.name().to_owned()),
                description.to_owned(),
            )]
        };
        match self {
            Self::WorkspaceRead => whole("Read the files and folders in your workspace."),
            Self::Views => whole("Add pages to the sidebar."),
            Self::ObjectTypes => whole(
                "Add its own kinds of files to your workspace, and create, change, move and \
                 delete them.",
            ),
            Self::Network { hosts } => hosts
                .iter()
                .map(|host| (Grant::Host(host.clone()), format!("Connect to {host}.")))
                .collect(),
            Self::Commands { targets } => {
                let mut grants = whole("Add commands to search and let other plugins run them.");
                grants.extend(targets.iter().map(|target| {
                    let description = match target.split_once('/') {
                        Some((plugin, command)) => {
                            format!("Run the {command} command of the {plugin} plugin.")
                        }
                        None => format!("Run the commands the {target} plugin offers."),
                    };
                    (Grant::Target(target.clone()), description)
                }));
                grants
            }
            Self::InboxSections => whole("Add sections to the Files page."),
            Self::Settings => whole("Add a page to Settings."),
            Self::Tools { read_only } => {
                let mut grants = whole("Offer tools that AI assistants can use.");
                grants.extend(read_only.iter().map(|tool| {
                    (
                        Grant::ReadOnly(tool.clone()),
                        format!("Let AI use its “{tool}” tool without asking you."),
                    )
                }));
                grants
            }
            Self::Ai => whole(
                "Send your messages, chats and this workspace's content to the AI providers you \
                 set up, keep the chats in your workspace, and search the web and read public \
                 web pages when the AI asks to.",
            ),
            Self::Speech => whole(
                "Record your microphone and the sound other apps play, and turn speech into \
                 text on this computer.",
            ),
            Self::GlobalShortcuts { shortcuts } => {
                let keys: Vec<String> = shortcuts
                    .iter()
                    .map(|shortcut| {
                        format!("{} ({})", shortcut.title, keys_label(shortcut.keys_here()))
                    })
                    .collect();
                whole(&format!(
                    "Answer keyboard shortcuts in any app, even with Noura's windows closed: {}.",
                    keys.join(", ")
                ))
            }
            Self::Paste => whole("Paste text into the app you're typing in."),
            Self::MenuBarItems => whole("Add items to Noura's menu bar menu."),
            Self::Notifications => whole("Show notifications."),
            Self::Reminders => whole("Schedule reminders."),
            Self::Events { events } => {
                let titles: Vec<&str> = events.iter().map(|event| event.title.as_str()).collect();
                whole(&format!(
                    "Tell Noura when these happen, so your Orbs can act on them: {}.",
                    titles.join(", ")
                ))
            }
        }
    }

    /// The events `capabilities` declares.
    pub fn events(capabilities: &[Self]) -> Vec<EventDeclaration> {
        capabilities
            .iter()
            .flat_map(|capability| match capability {
                Self::Events { events } => events.clone(),
                _ => Vec::new(),
            })
            .collect()
    }

    /// The shortcuts `capabilities` declares.
    pub fn shortcuts(capabilities: &[Self]) -> Vec<ShortcutDeclaration> {
        capabilities
            .iter()
            .flat_map(|capability| match capability {
                Self::GlobalShortcuts { shortcuts } => shortcuts.clone(),
                _ => Vec::new(),
            })
            .collect()
    }

    /// The tools that `capabilities` says only read the workspace. Pass
    /// what a plugin was granted, not what it declares, so a tool runs
    /// without asking only once you approved it.
    pub fn read_only_tools(capabilities: &[Self]) -> Vec<String> {
        capabilities
            .iter()
            .flat_map(|capability| match capability {
                Self::Tools { read_only } => read_only.clone(),
                _ => Vec::new(),
            })
            .collect()
    }

    /// Whether `capabilities` holds the capability called `name`.
    pub fn holds(capabilities: &[Self], name: &str) -> bool {
        capabilities
            .iter()
            .any(|capability| capability.name() == name)
    }

    /// The hosts `capabilities` lets a plugin connect to.
    pub fn hosts(capabilities: &[Self]) -> Vec<String> {
        capabilities
            .iter()
            .flat_map(|capability| match capability {
                Self::Network { hosts } => hosts.clone(),
                _ => Vec::new(),
            })
            .collect()
    }

    /// Whether `capabilities` lets a plugin run the command `command` of
    /// the plugin `plugin`: a target names the command or its plugin.
    pub fn allows_target(capabilities: &[Self], plugin: &str, command: &str) -> bool {
        capabilities.iter().any(|capability| match capability {
            Self::Commands { targets } => {
                targets.iter().any(|target| match target.split_once('/') {
                    Some((p, c)) => p == plugin && c == command,
                    None => target == plugin,
                })
            }
            _ => false,
        })
    }

    /// Whether the command targets `one` and `other` share a call: they are
    /// the same, or one is the whole plugin whose command the other is.
    pub fn targets_overlap(one: &str, other: &str) -> bool {
        covers(one, other) || covers(other, one)
    }

    /// What `update` declares that `installed` doesn't: whole
    /// capabilities, and the hosts, command targets and read-only tools
    /// the installed build doesn't list. An update that only removes adds
    /// nothing.
    pub fn added(installed: &[Self], update: &[Self]) -> Vec<Self> {
        update
            .iter()
            .filter_map(|capability| {
                let Some(known) = installed
                    .iter()
                    .find(|known| known.name() == capability.name())
                else {
                    return Some(capability.clone());
                };
                match (capability, known) {
                    (Self::Network { hosts }, Self::Network { hosts: known }) => {
                        let hosts = missing(hosts, known);
                        (!hosts.is_empty()).then_some(Self::Network { hosts })
                    }
                    (Self::Commands { targets }, Self::Commands { targets: known }) => {
                        let targets: Vec<String> = targets
                            .iter()
                            .filter(|target| !known.iter().any(|known| covers(known, target)))
                            .cloned()
                            .collect();
                        (!targets.is_empty()).then_some(Self::Commands { targets })
                    }
                    // A tool that would run without asking waits for you.
                    (Self::Tools { read_only }, Self::Tools { read_only: known }) => {
                        let read_only = missing(read_only, known);
                        (!read_only.is_empty()).then_some(Self::Tools { read_only })
                    }
                    // A new shortcut, or new keys for one, waits for you.
                    (
                        Self::GlobalShortcuts { shortcuts },
                        Self::GlobalShortcuts { shortcuts: known },
                    ) => shortcuts
                        .iter()
                        .any(|shortcut| !known.contains(shortcut))
                        .then(|| capability.clone()),
                    // So does a new event.
                    (Self::Events { events }, Self::Events { events: known }) => events
                        .iter()
                        .any(|event| !known.contains(event))
                        .then(|| capability.clone()),
                    _ => None,
                }
            })
            .collect()
    }

    /// What a plugin that declares `declared` may use once you approved
    /// `approved`: the capabilities in both, each with the hosts, targets
    /// and read-only tools in both. A plugin covers each of its commands,
    /// so of `tasks` and `tasks/create` the command is in both. A network capability left without
    /// hosts goes.
    pub fn granted(declared: &[Self], approved: &[Self]) -> Vec<Self> {
        declared
            .iter()
            .filter_map(|capability| {
                let known = approved
                    .iter()
                    .find(|known| known.name() == capability.name())?;
                match (capability, known) {
                    (Self::Network { hosts }, Self::Network { hosts: known }) => {
                        let hosts = shared(hosts, known);
                        (!hosts.is_empty()).then_some(Self::Network { hosts })
                    }
                    (Self::Commands { targets }, Self::Commands { targets: known }) => {
                        Some(Self::Commands {
                            targets: shared_targets(targets, known),
                        })
                    }
                    (Self::Tools { read_only }, Self::Tools { read_only: known }) => {
                        Some(Self::Tools {
                            read_only: shared(read_only, known),
                        })
                    }
                    _ => Some(capability.clone()),
                }
            })
            .collect()
    }

    /// Add `more` to `approved`, merging hosts, targets and read-only
    /// tools into the capabilities approved already.
    pub fn approve(approved: &mut Vec<Self>, more: &[Self]) {
        for capability in more {
            let Some(known) = approved
                .iter_mut()
                .find(|known| known.name() == capability.name())
            else {
                approved.push(capability.clone());
                continue;
            };
            match (capability, known) {
                (Self::Network { hosts: values }, Self::Network { hosts: known })
                | (Self::Commands { targets: values }, Self::Commands { targets: known })
                | (Self::Tools { read_only: values }, Self::Tools { read_only: known }) => {
                    for value in values {
                        if !known.contains(value) {
                            known.push(value.clone());
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Take `grant` out of `approved`. Revoking the last host takes the
    /// network capability with it; the commands capability stays without
    /// targets, and the tools capability without read-only tools.
    pub fn revoke(approved: &mut Vec<Self>, grant: &Grant) {
        match grant {
            Grant::Capability(name) => approved.retain(|capability| capability.name() != name),
            Grant::Host(host) => {
                for capability in approved.iter_mut() {
                    if let Self::Network { hosts } = capability {
                        hosts.retain(|known| known != host);
                    }
                }
                approved.retain(
                    |capability| !matches!(capability, Self::Network { hosts } if hosts.is_empty()),
                );
            }
            Grant::Target(target) => {
                for capability in approved.iter_mut() {
                    if let Self::Commands { targets } = capability {
                        targets.retain(|known| known != target);
                    }
                }
            }
            Grant::ReadOnly(tool) => {
                for capability in approved.iter_mut() {
                    if let Self::Tools { read_only } = capability {
                        read_only.retain(|known| known != tool);
                    }
                }
            }
        }
    }
}

/// The values in `values` that `known` lacks.
fn missing(values: &[String], known: &[String]) -> Vec<String> {
    values
        .iter()
        .filter(|value| !known.contains(value))
        .cloned()
        .collect()
}

/// Whether the command target `one` allows every call that `other` does:
/// it is the same, or the whole plugin whose command `other` is.
fn covers(one: &str, other: &str) -> bool {
    one == other
        || other
            .split_once('/')
            .is_some_and(|(plugin, _)| plugin == one)
}

/// The command targets that `values` and `known` both allow.
fn shared_targets(values: &[String], known: &[String]) -> Vec<String> {
    let mut shared: Vec<String> = Vec::new();
    for value in values {
        let both = known.iter().filter_map(|known| {
            if covers(known, value) {
                Some(value)
            } else {
                covers(value, known).then_some(known)
            }
        });
        for target in both {
            if !shared.contains(target) {
                shared.push(target.clone());
            }
        }
    }
    shared
}

/// The values in both lists, in the order of `values`.
fn shared(values: &[String], known: &[String]) -> Vec<String> {
    values
        .iter()
        .filter(|value| known.contains(value))
        .cloned()
        .collect()
}

/// Read and check the manifest in `folder`. The entry component's path
/// must stay inside the folder; [`crate::PluginHost::inspect`] also checks
/// that the file it names is there and isn't a link that leaves it.
pub fn read_manifest(folder: &Path) -> Result<PluginManifest, InstallError> {
    read_manifest_bytes(folder).map(|(manifest, _)| manifest)
}

/// [`read_manifest`], with the bytes it parsed.
pub(crate) fn read_manifest_bytes(
    folder: &Path,
) -> Result<(PluginManifest, Vec<u8>), InstallError> {
    let read = folder.canonicalize().and_then(|folder| {
        let path = folder.join(MANIFEST_FILE).canonicalize()?;
        // A link that leaves the folder would put another file's text in
        // what a refusal says.
        Ok(path.starts_with(&folder).then_some(path))
    });
    let path = match read {
        Ok(Some(path)) => path,
        Ok(None) => {
            return Err(InstallError::new(
                InstallErrorCode::InvalidManifest,
                format!("{MANIFEST_FILE} is a link to a file outside the plugin's folder."),
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(InstallError::new(
                InstallErrorCode::ManifestMissing,
                format!("The folder has no {MANIFEST_FILE}, so it isn't a plugin."),
            ));
        }
        Err(error) => return Err(InstallError::storage("read plugin.toml", &error)),
    };
    let bytes = read_regular(&path, MAX_MANIFEST_BYTES)
        .map_err(|error| InstallError::storage("read plugin.toml", &error))?
        .ok_or_else(|| {
            InstallError::new(
                InstallErrorCode::InvalidManifest,
                format!("{MANIFEST_FILE} isn't a file, or is larger than 64 KB."),
            )
        })?;
    let text = std::str::from_utf8(&bytes).map_err(|_| {
        InstallError::new(
            InstallErrorCode::InvalidManifest,
            format!("{MANIFEST_FILE} isn't UTF-8 text."),
        )
    })?;
    let manifest = PluginManifest::parse(text)?;
    Ok((manifest, bytes))
}

/// The bytes of the regular file at `path`, a path without links, or none
/// when it is something else, such as a pipe that never ends, or holds
/// more than `most` bytes, however it grows while it is read.
pub(crate) fn read_regular(path: &Path, most: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    // Opening a pipe would wait for its writer, and a link could have
    // taken the file's place since its path was checked.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(
        &mut options,
        libc::O_NONBLOCK | libc::O_NOFOLLOW,
    );
    if !std::fs::symlink_metadata(path)?.is_file() {
        return Ok(None);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= most).then_some(bytes))
}

impl PluginManifest {
    /// Parse and check a manifest's text.
    pub fn parse(text: &str) -> Result<Self, InstallError> {
        // First, since a manifest for a later Noura may also hold fields
        // this one doesn't know.
        if let Some(refused) = newer_interface(text) {
            return Err(refused);
        }
        let raw: RawManifest = toml::from_str(text).map_err(|error| {
            let at = error.span().map(|span| position(text, span.start));
            located(
                InstallErrorCode::InvalidManifest,
                text,
                error.span(),
                format!(
                    "{MANIFEST_FILE} isn't valid{}: {}",
                    at.map(|(line, column)| format!(" at line {line}, column {column}"))
                        .unwrap_or_default(),
                    error.message().trim_end()
                ),
            )
        })?;
        raw.check(text)
    }

    /// Look up `[i18n.<lang>]`, trying exact normalized tag (`fr-ca`) then
    /// primary subtag (`fr`).
    fn locale_entry(&self, lang_code: &str) -> Option<&ManifestLocale> {
        let normalized = lang_code.trim().to_ascii_lowercase().replace('_', "-");
        if normalized.is_empty() {
            return None;
        }
        self.i18n.get(&normalized).or_else(|| {
            let (base, _) = normalized.split_once('-')?;
            self.i18n.get(base)
        })
    }

    /// The plugin's display name for `lang_code`, falling back to [`Self::name`].
    pub fn localized_name<'a>(&'a self, lang_code: &str) -> &'a str {
        self.locale_entry(lang_code)
            .and_then(|entry| entry.name.as_deref())
            .unwrap_or(&self.name)
    }

    /// The plugin's description for `lang_code`, falling back to [`Self::description`].
    pub fn localized_description<'a>(&'a self, lang_code: &str) -> Option<&'a str> {
        self.locale_entry(lang_code)
            .and_then(|entry| entry.description.as_deref())
            .or(self.description.as_deref())
    }

    /// The shortcut title for `id` in `lang_code`, falling back to `default`.
    pub fn localized_shortcut_title<'a>(
        &'a self,
        id: &str,
        default: &'a str,
        lang_code: &str,
    ) -> &'a str {
        self.locale_entry(lang_code)
            .and_then(|entry| entry.shortcuts.get(id))
            .map_or(default, |entry| entry.title.as_str())
    }

    /// The event title for `id` in `lang_code`, falling back to `default`.
    pub fn localized_event_title<'a>(
        &'a self,
        id: &str,
        default: &'a str,
        lang_code: &str,
    ) -> &'a str {
        self.locale_entry(lang_code)
            .and_then(|entry| entry.events.get(id))
            .map_or(default, |entry| entry.title.as_str())
    }

    /// The tool words for `tool` in `lang_code`, merging localized fields over
    /// the default words in [`Self::tool_words`].
    pub fn localized_tool_words(&self, tool: &str, lang_code: &str) -> Option<ToolWord> {
        let base = self.tool_words.get(tool);
        let localized = self
            .locale_entry(lang_code)
            .and_then(|entry| entry.tools.get(tool))
            .map(|entry| &entry.words);
        match (base, localized) {
            (None, None) => None,
            (Some(base), None) => Some(base.clone()),
            (None, Some(localized)) => Some(localized.clone()),
            (Some(base), Some(localized)) => Some(ToolWord {
                ask: localized.ask.clone().or_else(|| base.ask.clone()),
                doing: localized.doing.clone().or_else(|| base.doing.clone()),
                done: localized.done.clone().or_else(|| base.done.clone()),
            }),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct RawManifest {
    id: Spanned<String>,
    name: Spanned<String>,
    #[serde(default)]
    description: Option<Spanned<String>>,
    #[serde(default)]
    icon: Option<Spanned<String>>,
    version: Spanned<String>,
    interface_version: Spanned<String>,
    entry: Spanned<String>,
    platforms: Spanned<Vec<Spanned<String>>>,
    #[serde(default)]
    capabilities: Vec<RawCapability>,
    #[serde(default)]
    i18n: BTreeMap<String, Spanned<ManifestLocale>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCapability {
    name: Spanned<String>,
    hosts: Option<Spanned<Vec<Spanned<String>>>>,
    targets: Option<Spanned<Vec<Spanned<String>>>>,
    shortcuts: Option<Spanned<Vec<Spanned<ShortcutDeclaration>>>>,
    events: Option<Spanned<Vec<Spanned<EventDeclaration>>>>,
    #[serde(rename = "read-only")]
    read_only: Option<Spanned<Vec<Spanned<String>>>>,
    words: Option<Spanned<BTreeMap<String, ToolWord>>>,
}

impl RawManifest {
    fn check(self, text: &str) -> Result<PluginManifest, InstallError> {
        self.check_for(text, Platform::current())
    }

    fn check_for(self, text: &str, current: Platform) -> Result<PluginManifest, InstallError> {
        let invalid = |span: Range<usize>, message: String| {
            located(InstallErrorCode::InvalidManifest, text, Some(span), message)
        };
        let id = self.id.get_ref();
        if id == KERNEL_PLUGIN_ID || workspace_format::is_person_settings_id(id) {
            return Err(invalid(
                self.id.span(),
                format!("The plugin ID \u{201c}{id}\u{201d} names Noura's own tools."),
            ));
        }
        if workspace_format::is_kernel_module_id(id) {
            return Err(invalid(
                self.id.span(),
                format!("The plugin ID \u{201c}{id}\u{201d} names a part of Noura."),
            ));
        }
        if !valid_plugin_id(id) {
            return Err(invalid(
                self.id.span(),
                format!(
                    "The plugin ID \u{201c}{id}\u{201d} must start with a lowercase letter and \
                     hold only lowercase letters, digits and hyphens, up to {MAX_ID_LENGTH} \
                     characters."
                ),
            ));
        }
        let name = self.name.get_ref().trim();
        if name.is_empty()
            || name.chars().count() > MAX_NAME_LENGTH
            || name.chars().any(char::is_control)
        {
            return Err(invalid(
                self.name.span(),
                format!("The plugin's name must be 1 to {MAX_NAME_LENGTH} characters of text."),
            ));
        }
        let description = match self.description {
            Some(description) => {
                let text_value = description.get_ref().trim();
                if text_value.is_empty()
                    || text_value.chars().count() > MAX_DESCRIPTION_LENGTH
                    || text_value.chars().any(char::is_control)
                {
                    return Err(invalid(
                        description.span(),
                        format!(
                            "The plugin's description must be 1 to {MAX_DESCRIPTION_LENGTH} \
                             characters of text."
                        ),
                    ));
                }
                Some(text_value.to_owned())
            }
            None => None,
        };
        let icon = match self.icon {
            Some(icon) => Some(PageIcon::from_name(icon.get_ref()).ok_or_else(|| {
                invalid(
                    icon.span(),
                    format!(
                        "Noura has no icon \u{201c}{}\u{201d} for a plugin. Use one of {}, or \
                         leave it out.",
                        icon.get_ref(),
                        PageIcon::ALL.map(PageIcon::name).join(", ")
                    ),
                )
            })?),
            None => None,
        };
        let version = semver::Version::parse(self.version.get_ref()).map_err(|_| {
            invalid(
                self.version.span(),
                format!(
                    "The version \u{201c}{}\u{201d} isn't a semantic version such as 1.0.0.",
                    self.version.get_ref()
                ),
            )
        })?;
        let interface_version = semver::Version::parse(self.interface_version.get_ref())
            .ok()
            .filter(|version| {
                INTERFACE_VERSIONS
                    .iter()
                    .any(|known| version.to_string() == *known)
            })
            .ok_or_else(|| {
                located(
                    InstallErrorCode::UnknownInterfaceVersion,
                    text,
                    Some(self.interface_version.span()),
                    format!(
                        "This plugin needs plugin interface {}. This version of Noura runs \
                         interface {}.",
                        self.interface_version.get_ref(),
                        INTERFACE_VERSIONS.join(", ")
                    ),
                )
            })?;
        let entry = self.entry.get_ref();
        if !stays_inside(entry) {
            return Err(located(
                InstallErrorCode::EntryOutsideFolder,
                text,
                Some(self.entry.span()),
                format!(
                    "The entry component \u{201c}{entry}\u{201d} isn't inside the plugin's \
                     folder."
                ),
            ));
        }
        let platforms = platforms(&self.platforms, text, current)?;
        let mut capabilities = Vec::with_capacity(self.capabilities.len());
        let mut tool_words = BTreeMap::new();
        for raw in self.capabilities {
            let span = raw.name.span();
            let capability = raw.check(text)?;
            if !platforms.contains(&Platform::Desktop) && capability.is_desktop_only() {
                return Err(invalid(
                    span,
                    format!(
                        "The {} capability is only available on desktop.",
                        capability.name()
                    ),
                ));
            }
            if capabilities
                .iter()
                .any(|known: &Capability| known.name() == capability.name())
            {
                return Err(invalid(
                    span,
                    format!(
                        "{MANIFEST_FILE} lists the capability {} twice.",
                        capability.name()
                    ),
                ));
            }
            if let Some(words) = raw.words {
                let span = words.span();
                if capability.name() != "tools" {
                    return Err(invalid(
                        span,
                        format!("The {} capability doesn't take words.", capability.name()),
                    ));
                }
                for (tool, word) in words.get_ref() {
                    if !valid_tool_name(tool) {
                        return Err(invalid(
                            span.clone(),
                            format!(
                                "The tool name \u{201c}{tool}\u{201d} in words must start with a \
                                 lowercase letter and hold only lowercase letters, digits, \
                                 hyphens and underscores."
                            ),
                        ));
                    }
                    for (field, word) in [
                        ("ask", &word.ask),
                        ("doing", &word.doing),
                        ("done", &word.done),
                    ] {
                        let Some(word) = word else {
                            continue;
                        };
                        if word.is_empty()
                            || word.chars().count() > MAX_TOOL_WORD_CHARS
                            || word.contains(['\n', '\r'])
                        {
                            return Err(invalid(
                                span.clone(),
                                format!(
                                    "The {field} word of {tool} must be 1 to \
                                     {MAX_TOOL_WORD_CHARS} characters on one line."
                                ),
                            ));
                        }
                    }
                    tool_words.insert(tool.clone(), word.clone());
                }
            }
            capabilities.push(capability);
        }
        let mut i18n = BTreeMap::new();
        for (lang, entry) in self.i18n {
            let span = entry.span();
            if !valid_lang_key(&lang) {
                return Err(invalid(
                    span,
                    format!(
                        "The language key \u{201c}{lang}\u{201d} under [i18n] must be 2 to \
                         {MAX_LANG_KEY_LENGTH} lowercase letters, digits or hyphens, starting \
                         with a letter."
                    ),
                ));
            }
            let raw_locale = entry.into_inner();
            let localized_name = match raw_locale.name {
                Some(value) => {
                    let trimmed = value.trim();
                    if trimmed.is_empty()
                        || trimmed.chars().count() > MAX_NAME_LENGTH
                        || trimmed.chars().any(char::is_control)
                    {
                        return Err(invalid(
                            span,
                            format!(
                                "The localized name for \u{201c}{lang}\u{201d} must be 1 to \
                                 {MAX_NAME_LENGTH} characters of text."
                            ),
                        ));
                    }
                    Some(trimmed.to_owned())
                }
                None => None,
            };
            let localized_description = match raw_locale.description {
                Some(value) => {
                    let trimmed = value.trim();
                    if trimmed.is_empty()
                        || trimmed.chars().count() > MAX_DESCRIPTION_LENGTH
                        || trimmed.chars().any(char::is_control)
                    {
                        return Err(invalid(
                            span,
                            format!(
                                "The localized description for \u{201c}{lang}\u{201d} must be 1 \
                                 to {MAX_DESCRIPTION_LENGTH} characters of text."
                            ),
                        ));
                    }
                    Some(trimmed.to_owned())
                }
                None => None,
            };
            let mut shortcuts = BTreeMap::new();
            for (shortcut_id, title_entry) in raw_locale.shortcuts {
                if !valid_plugin_id(&shortcut_id) {
                    return Err(invalid(
                        span.clone(),
                        format!(
                            "The shortcut ID \u{201c}{shortcut_id}\u{201d} in [i18n.{lang}] must \
                             start with a lowercase letter and hold only lowercase letters, \
                             digits and hyphens."
                        ),
                    ));
                }
                let trimmed = title_entry.title.trim();
                if trimmed.is_empty()
                    || trimmed.chars().count() > MAX_NAME_LENGTH
                    || trimmed.chars().any(char::is_control)
                {
                    return Err(invalid(
                        span.clone(),
                        format!(
                            "The localized title for shortcut \u{201c}{shortcut_id}\u{201d} in \
                             [i18n.{lang}] must be 1 to {MAX_NAME_LENGTH} characters of text."
                        ),
                    ));
                }
                shortcuts.insert(
                    shortcut_id,
                    TitleEntry {
                        title: trimmed.to_owned(),
                    },
                );
            }
            let mut events = BTreeMap::new();
            for (event_id, title_entry) in raw_locale.events {
                if !valid_plugin_id(&event_id) {
                    return Err(invalid(
                        span.clone(),
                        format!(
                            "The event ID \u{201c}{event_id}\u{201d} in [i18n.{lang}] must start \
                             with a lowercase letter and hold only lowercase letters, digits and \
                             hyphens."
                        ),
                    ));
                }
                let trimmed = title_entry.title.trim();
                if trimmed.is_empty()
                    || trimmed.chars().count() > MAX_NAME_LENGTH
                    || trimmed.chars().any(char::is_control)
                {
                    return Err(invalid(
                        span.clone(),
                        format!(
                            "The localized title for event \u{201c}{event_id}\u{201d} in \
                             [i18n.{lang}] must be 1 to {MAX_NAME_LENGTH} characters of text."
                        ),
                    ));
                }
                events.insert(
                    event_id,
                    TitleEntry {
                        title: trimmed.to_owned(),
                    },
                );
            }
            let mut tools = BTreeMap::new();
            for (tool, tool_locale) in raw_locale.tools {
                if !valid_tool_name(&tool) {
                    return Err(invalid(
                        span.clone(),
                        format!(
                            "The tool name \u{201c}{tool}\u{201d} in [i18n.{lang}] must start \
                             with a lowercase letter and hold only lowercase letters, digits, \
                             hyphens and underscores."
                        ),
                    ));
                }
                for (field, word) in [
                    ("ask", &tool_locale.words.ask),
                    ("doing", &tool_locale.words.doing),
                    ("done", &tool_locale.words.done),
                ] {
                    let Some(word) = word else {
                        continue;
                    };
                    if word.is_empty()
                        || word.chars().count() > MAX_TOOL_WORD_CHARS
                        || word.contains(['\n', '\r'])
                    {
                        return Err(invalid(
                            span.clone(),
                            format!(
                                "The {field} word of {tool} in [i18n.{lang}] must be 1 to \
                                 {MAX_TOOL_WORD_CHARS} characters on one line."
                            ),
                        ));
                    }
                }
                tools.insert(tool, tool_locale);
            }
            i18n.insert(
                lang,
                ManifestLocale {
                    name: localized_name,
                    description: localized_description,
                    shortcuts,
                    events,
                    tools,
                },
            );
        }
        Ok(PluginManifest {
            id: id.clone(),
            name: name.to_owned(),
            description,
            icon,
            version,
            interface_version,
            entry: entry.clone(),
            platforms,
            capabilities,
            tool_words,
            i18n,
        })
    }
}

impl RawCapability {
    /// The shortcuts a `global-shortcuts` capability declares: at least
    /// one, each with a valid ID, a title and keys, and no ID twice.
    fn shortcuts(&self, text: &str) -> Result<Vec<ShortcutDeclaration>, InstallError> {
        let invalid = |span: Range<usize>, message: String| {
            located(InstallErrorCode::InvalidManifest, text, Some(span), message)
        };
        let Some(listed) = &self.shortcuts else {
            return Err(invalid(
                self.name.span(),
                "The global-shortcuts capability needs shortcuts.".to_owned(),
            ));
        };
        if listed.get_ref().is_empty() {
            return Err(invalid(
                listed.span(),
                "The global-shortcuts capability needs at least one shortcut.".to_owned(),
            ));
        }
        let mut shortcuts: Vec<ShortcutDeclaration> = Vec::new();
        for shortcut in listed.get_ref() {
            let span = shortcut.span();
            let shortcut = shortcut.get_ref();
            if !valid_plugin_id(&shortcut.id) {
                return Err(invalid(
                    span,
                    format!(
                        "The shortcut ID \u{201c}{}\u{201d} must start with a lowercase letter \
                         and hold only lowercase letters, digits and hyphens.",
                        shortcut.id
                    ),
                ));
            }
            let title = shortcut.title.trim();
            if title.is_empty()
                || title.chars().count() > MAX_NAME_LENGTH
                || title.chars().any(char::is_control)
            {
                return Err(invalid(
                    span,
                    format!(
                        "A shortcut's title must be 1 to {MAX_NAME_LENGTH} characters of text."
                    ),
                ));
            }
            let every_keys = [
                Some(&shortcut.keys),
                shortcut.macos_keys.as_ref(),
                shortcut.windows_keys.as_ref(),
                shortcut.linux_keys.as_ref(),
            ];
            if let Some(keys) = every_keys
                .into_iter()
                .flatten()
                .find(|keys| !valid_keys(keys))
            {
                return Err(invalid(
                    span,
                    format!(
                        "The keys \u{201c}{keys}\u{201d} aren't modifiers among Ctrl, Alt, Shift \
                         and Cmd joined by + and then one key, such as Alt+Space."
                    ),
                ));
            }
            if shortcuts.iter().any(|known| known.id == shortcut.id) {
                return Err(invalid(
                    span,
                    format!("{MANIFEST_FILE} lists the shortcut {} twice.", shortcut.id),
                ));
            }
            shortcuts.push(ShortcutDeclaration {
                id: shortcut.id.clone(),
                title: title.to_owned(),
                keys: shortcut.keys.clone(),
                macos_keys: shortcut.macos_keys.clone(),
                windows_keys: shortcut.windows_keys.clone(),
                linux_keys: shortcut.linux_keys.clone(),
            });
        }
        Ok(shortcuts)
    }

    /// The tools a `tools` capability says only read the workspace: none
    /// when it lists none, each a valid tool name, sorted and without
    /// repeats.
    fn read_only(&self, text: &str) -> Result<Vec<String>, InstallError> {
        let Some(listed) = &self.read_only else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        for name in listed.get_ref() {
            if !valid_tool_name(name.get_ref()) {
                return Err(located(
                    InstallErrorCode::InvalidManifest,
                    text,
                    Some(name.span()),
                    format!(
                        "The tool name \u{201c}{}\u{201d} must start with a lowercase letter and \
                         hold only lowercase letters, digits, hyphens and underscores.",
                        name.get_ref()
                    ),
                ));
            }
            names.push(name.get_ref().clone());
        }
        names.sort();
        names.dedup();
        Ok(names)
    }

    /// The events an `events` capability declares: at least one, each with
    /// a valid ID and a title, and no ID twice.
    fn events(&self, text: &str) -> Result<Vec<EventDeclaration>, InstallError> {
        let invalid = |span: Range<usize>, message: String| {
            located(InstallErrorCode::InvalidManifest, text, Some(span), message)
        };
        let Some(listed) = &self.events else {
            return Err(invalid(
                self.name.span(),
                "The events capability needs events.".to_owned(),
            ));
        };
        if listed.get_ref().is_empty() {
            return Err(invalid(
                listed.span(),
                "The events capability needs at least one event.".to_owned(),
            ));
        }
        let mut events: Vec<EventDeclaration> = Vec::new();
        for event in listed.get_ref() {
            let span = event.span();
            let event = event.get_ref();
            if !valid_plugin_id(&event.id) {
                return Err(invalid(
                    span,
                    format!(
                        "The event ID \u{201c}{}\u{201d} must start with a lowercase letter and \
                         hold only lowercase letters, digits and hyphens.",
                        event.id
                    ),
                ));
            }
            let title = event.title.trim();
            if title.is_empty()
                || title.chars().count() > MAX_NAME_LENGTH
                || title.chars().any(char::is_control)
            {
                return Err(invalid(
                    span,
                    format!("An event's title must be 1 to {MAX_NAME_LENGTH} characters of text."),
                ));
            }
            if events.iter().any(|known| known.id == event.id) {
                return Err(invalid(
                    span,
                    format!("{MANIFEST_FILE} lists the event {} twice.", event.id),
                ));
            }
            events.push(EventDeclaration {
                id: event.id.clone(),
                title: title.to_owned(),
            });
        }
        Ok(events)
    }

    fn check(&self, text: &str) -> Result<Capability, InstallError> {
        let name = self.name.get_ref().as_str();
        let misplaced = |field: &str, span: Range<usize>| {
            located(
                InstallErrorCode::InvalidManifest,
                text,
                Some(span),
                format!("The {name} capability doesn't take {field}."),
            )
        };
        if name != "network"
            && let Some(hosts) = &self.hosts
        {
            return Err(misplaced("hosts", hosts.span()));
        }
        if name != "commands"
            && let Some(targets) = &self.targets
        {
            return Err(misplaced("targets", targets.span()));
        }
        if name != "global-shortcuts"
            && let Some(shortcuts) = &self.shortcuts
        {
            return Err(misplaced("shortcuts", shortcuts.span()));
        }
        if name != "events"
            && let Some(events) = &self.events
        {
            return Err(misplaced("events", events.span()));
        }
        if name != "tools"
            && let Some(read_only) = &self.read_only
        {
            return Err(misplaced("read-only", read_only.span()));
        }
        match name {
            "workspace-read" => Ok(Capability::WorkspaceRead),
            "views" => Ok(Capability::Views),
            "object-types" => Ok(Capability::ObjectTypes),
            "network" => Ok(Capability::Network {
                hosts: values(self.hosts.as_ref(), &self.name, text, "hosts", valid_host)?,
            }),
            "commands" => Ok(Capability::Commands {
                targets: match &self.targets {
                    Some(_) => values(
                        self.targets.as_ref(),
                        &self.name,
                        text,
                        "targets",
                        valid_target,
                    )?,
                    None => Vec::new(),
                },
            }),
            "inbox-sections" => Ok(Capability::InboxSections),
            "settings" => Ok(Capability::Settings),
            "tools" => Ok(Capability::Tools {
                read_only: self.read_only(text)?,
            }),
            "ai" => Ok(Capability::Ai),
            "speech" => Ok(Capability::Speech),
            "paste" => Ok(Capability::Paste),
            "menu-bar-items" => Ok(Capability::MenuBarItems),
            "notifications" => Ok(Capability::Notifications),
            "reminders" => Ok(Capability::Reminders),
            "global-shortcuts" => Ok(Capability::GlobalShortcuts {
                shortcuts: self.shortcuts(text)?,
            }),
            "events" => Ok(Capability::Events {
                events: self.events(text)?,
            }),
            other => Err(located(
                InstallErrorCode::UnknownCapability,
                text,
                Some(self.name.span()),
                format!("{MANIFEST_FILE} asks for a capability Noura doesn't know: {other}."),
            )),
        }
    }
}

/// The hosts or targets a capability lists: at least one, each valid,
/// sorted and without repeats.
fn values(
    list: Option<&Spanned<Vec<Spanned<String>>>>,
    capability: &Spanned<String>,
    text: &str,
    field: &str,
    valid: fn(&str) -> bool,
) -> Result<Vec<String>, InstallError> {
    let name = capability.get_ref();
    let Some(list) = list.filter(|list| !list.get_ref().is_empty()) else {
        return Err(located(
            InstallErrorCode::InvalidManifest,
            text,
            Some(capability.span()),
            format!("The {name} capability needs a list of {field}."),
        ));
    };
    let mut values = Vec::with_capacity(list.get_ref().len());
    for value in list.get_ref() {
        if !valid(value.get_ref()) {
            return Err(located(
                InstallErrorCode::InvalidManifest,
                text,
                Some(value.span()),
                format!(
                    "\u{201c}{}\u{201d} isn't valid in the {name} capability's {field}.",
                    value.get_ref()
                ),
            ));
        }
        values.push(value.get_ref().clone());
    }
    values.sort();
    values.dedup();
    Ok(values)
}

fn platforms(
    list: &Spanned<Vec<Spanned<String>>>,
    text: &str,
    current: Platform,
) -> Result<Vec<Platform>, InstallError> {
    let mut platforms = Vec::new();
    for platform in list.get_ref() {
        let known = match platform.get_ref().as_str() {
            "desktop" => Platform::Desktop,
            "mobile" => Platform::Mobile,
            "web" => Platform::Web,
            other => {
                return Err(located(
                    InstallErrorCode::InvalidManifest,
                    text,
                    Some(platform.span()),
                    format!("Noura doesn't know the platform \u{201c}{other}\u{201d}."),
                ));
            }
        };
        if !platforms.contains(&known) {
            platforms.push(known);
        }
    }
    if !platforms.contains(&current) {
        let (code, message) = match current {
            Platform::Desktop => (
                InstallErrorCode::DesktopNotSupported,
                "This plugin doesn't list desktop among its platforms, so it can't run here.",
            ),
            Platform::Mobile => (
                InstallErrorCode::MobileNotSupported,
                "This plugin doesn't list mobile among its platforms, so it can't run here.",
            ),
            Platform::Web => (
                InstallErrorCode::InvalidManifest,
                "This plugin doesn't list web among its platforms, so it can't run here.",
            ),
        };
        return Err(located(code, text, Some(list.span()), message.to_owned()));
    }
    Ok(platforms)
}

/// Whether `id` is a plugin ID: a lowercase letter, then lowercase
/// letters, digits or hyphens. The workspace manifest's enabled plugins
/// list accepts the same IDs.
pub fn valid_plugin_id(id: &str) -> bool {
    let mut chars = id.chars();
    id.len() <= MAX_ID_LENGTH
        && chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A tool name as the `tools` interface takes it: up to 64 lowercase
/// letters, digits, hyphens and underscores, starting with a letter.
pub fn valid_tool_name(name: &str) -> bool {
    let mut chars = name.chars();
    name.len() <= 64
        && chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// A host name such as `api.example.com`: lowercase letters, digits,
/// hyphens and dots, with no empty label. A name on the local network,
/// such as `localhost`, `printer.local` or one without a dot, is never a
/// valid host: the web access boundary refuses them all.
fn valid_host(host: &str) -> bool {
    host.len() <= 253
        && host.contains('.')
        && !host.ends_with(".local")
        && !host.ends_with(".localhost")
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

/// A command target: a plugin's ID, for every command that plugin offers,
/// or `plugin/command` for one.
fn valid_target(target: &str) -> bool {
    match target.split_once('/') {
        Some((plugin, command)) => valid_plugin_id(plugin) && valid_command_id(command),
        None => valid_plugin_id(target),
    }
}

/// Whether `id` can name a plugin's command: the rules of a plugin ID.
pub fn valid_command_id(id: &str) -> bool {
    valid_plugin_id(id)
}

/// Whether `key` is a valid `[i18n.<lang>]` language key such as `fr` or
/// `fr-ca`.
fn valid_lang_key(key: &str) -> bool {
    let mut chars = key.chars();
    (2..=MAX_LANG_KEY_LENGTH).contains(&key.len())
        && chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !key.ends_with('-')
}

/// Whether a manifest's entry path, or an archive entry's, names a file
/// inside the plugin's folder: relative, with `/` between its parts and no
/// `.` or `..`.
pub(crate) fn stays_inside(entry: &str) -> bool {
    !entry.is_empty()
        && !entry.contains('\\')
        && !entry.starts_with('/')
        && entry.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.contains(':')
                && !part.chars().any(char::is_control)
        })
        && Path::new(entry)
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

/// An error that points at `span` in the manifest.
/// Why Noura refuses a manifest that asks for a later interface version
/// than it runs, or none when it doesn't ask for one.
fn newer_interface(text: &str) -> Option<InstallError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "kebab-case")]
    struct Asked {
        interface_version: Spanned<String>,
    }
    let asked = toml::from_str::<Asked>(text).ok()?.interface_version;
    let version = semver::Version::parse(asked.get_ref()).ok()?;
    let newest = INTERFACE_VERSIONS
        .iter()
        .filter_map(|known| semver::Version::parse(known).ok())
        .max()?;
    (version > newest).then(|| InstallError {
        detail: Some(format!(
            "The manifest asks for plugin interface {version}. This version of Noura runs {}.",
            INTERFACE_VERSIONS.join(", ")
        )),
        ..located(
            InstallErrorCode::UnknownInterfaceVersion,
            text,
            Some(asked.span()),
            "This plugin needs a newer version of Noura. Update Noura to use it.".to_owned(),
        )
    })
}

fn located(
    code: InstallErrorCode,
    text: &str,
    span: Option<Range<usize>>,
    message: String,
) -> InstallError {
    let (line, column) = span.map_or((None, None), |span| {
        let (line, column) = position(text, span.start);
        (Some(line), Some(column))
    });
    InstallError {
        code,
        message,
        line,
        column,
        detail: None,
    }
}

/// The line and column, counting from 1, of the byte at `offset`.
fn position(text: &str, offset: usize) -> (usize, usize) {
    let before = text.get(..offset).unwrap_or(text);
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |line| line.chars().count())
        + 1;
    (line, column)
}

/// Whether `keys` names a shortcut: zero or more modifiers among `Ctrl`,
/// `Alt`, `Shift` and `Cmd`, each once, joined by `+`, then one key, a
/// letter, a digit, `F1` to `F24` or a named key such as `Space`.
pub fn valid_keys(keys: &str) -> bool {
    let parts: Vec<&str> = keys.split('+').collect();
    let Some((key, modifiers)) = parts.split_last() else {
        return false;
    };
    let mut seen = Vec::new();
    for modifier in modifiers {
        if !MODIFIERS.contains(modifier) || seen.contains(modifier) {
            return false;
        }
        seen.push(*modifier);
    }
    let single = key.len() == 1
        && key
            .chars()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit());
    let function = key
        .strip_prefix('F')
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=24).contains(&number));
    single || function || NAMED_KEYS.contains(key)
}

/// The modifiers a shortcut's keys may hold, in the order Noura writes them.
pub const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Cmd"];

/// The keys a shortcut may end in besides letters, digits and F1 to F24.
pub const NAMED_KEYS: [&str; 14] = [
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "Backspace",
    "Delete",
    "Up",
    "Down",
    "Left",
    "Right",
    "Home",
    "End",
    "PageUp",
    "PageDown",
];

/// Each modifier as macOS menus write it, in the order they write them.
const MACOS_MODIFIERS: [(&str, char); 4] = [
    ("Ctrl", '\u{2303}'),
    ("Alt", '\u{2325}'),
    ("Shift", '\u{21e7}'),
    ("Cmd", '\u{2318}'),
];

/// Other names you may type for a modifier, as macOS labels its keys.
const MODIFIER_ALIASES: [(&str, &str); 3] =
    [("Control", "Ctrl"), ("Option", "Alt"), ("Command", "Cmd")];

/// `keys`, such as `Alt+Space`, as this computer's system writes them:
/// `⌥Space` on macOS, as its menus do, and `Alt+Space` elsewhere.
pub fn keys_label(keys: &str) -> String {
    keys_label_on(keys, cfg!(target_os = "macos"))
}

/// `keys` as macOS menus write them when `macos` holds, with `⌃`, `⌥`,
/// `⇧` and `⌘` in that order before the key, and as written otherwise.
/// Keys that aren't valid stay as written.
pub fn keys_label_on(keys: &str, macos: bool) -> String {
    let parts: Vec<&str> = keys.split('+').collect();
    let Some((key, modifiers)) = parts.split_last().filter(|_| macos && valid_keys(keys)) else {
        return keys.to_owned();
    };
    let mut label: String = MACOS_MODIFIERS
        .iter()
        .filter(|(name, _)| modifiers.contains(name))
        .map(|(_, symbol)| *symbol)
        .collect();
    label.push_str(key);
    label
}

/// Keys you typed, as the manifest writes them: `Alt+Space` from
/// `Alt+Space`, `Option+Space` or `⌥Space`, with the modifiers in
/// [`MODIFIERS`] order. `None` when they aren't valid keys.
pub fn keys_from_label(text: &str) -> Option<String> {
    let mut rest = text.trim();
    let mut modifiers: Vec<&str> = Vec::new();
    while let Some((name, symbol)) = MACOS_MODIFIERS
        .iter()
        .find(|(_, symbol)| rest.starts_with(*symbol))
    {
        if modifiers.contains(name) {
            return None;
        }
        modifiers.push(name);
        rest = rest[symbol.len_utf8()..].trim_start_matches('+');
    }
    let parts: Vec<&str> = rest.split('+').map(str::trim).collect();
    let (key, named) = parts.split_last()?;
    for modifier in named {
        let modifier = MODIFIER_ALIASES
            .iter()
            .find(|(alias, _)| alias == modifier)
            .map_or(*modifier, |(_, name)| *name);
        if !MODIFIERS.contains(&modifier) || modifiers.contains(&modifier) {
            return None;
        }
        modifiers.push(modifier);
    }
    let mut keys: Vec<&str> = MODIFIERS
        .iter()
        .copied()
        .filter(|name| modifiers.contains(name))
        .collect();
    keys.push(key);
    let keys = keys.join("+");
    valid_keys(&keys).then_some(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_for(text: &str, platform: Platform) -> Result<PluginManifest, InstallError> {
        let raw: RawManifest = toml::from_str(text).expect("valid TOML");
        raw.check_for(text, platform)
    }

    #[test]
    fn mobile_only_manifest_rejects_desktop_only_capabilities_but_dual_platform_allows_them() {
        let mobile_only = "\
id = \"shortcut-only\"
name = \"Shortcut only\"
version = \"0.1.0\"
interface-version = \"0.1.0\"
entry = \"plugin.wasm\"
platforms = [\"mobile\"]

[[capabilities]]
name = \"paste\"
";
        let err = parse_for(mobile_only, Platform::Mobile).unwrap_err();
        assert_eq!(err.code, InstallErrorCode::InvalidManifest);
        assert!(err.message.contains("desktop"), "{}", err.message);

        let dual = "\
id = \"shortcut-both\"
name = \"Shortcut both\"
version = \"0.1.0\"
interface-version = \"0.1.0\"
entry = \"plugin.wasm\"
platforms = [\"desktop\", \"mobile\"]

[[capabilities]]
name = \"paste\"
";
        let manifest = parse_for(dual, Platform::Mobile).unwrap();
        assert_eq!(manifest.platforms, [Platform::Desktop, Platform::Mobile]);
    }
}
