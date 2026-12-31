//! When a run asks you before a tool call (ADR 0009): each call's class,
//! the Orb's approval mode, the words an approval shows, the scopes it
//! offers and the signed records that carry your answer.
//!
//! Every call falls into one class, which the kernel decides from what
//! the tool declares and what the call touches, never from the model's
//! words:
//!
//! | Class | Auto | Ask | Full access |
//! |---|---|---|---|
//! | Read | runs | runs | runs |
//! | Reversible change | runs | asks | runs |
//! | Consequential | asks | asks | runs, except spending money, which asks |
//!
//! A call is consequential when its tool declares no effect, or declares
//! `external` or `spend`, or when it deletes, reads or writes outside the
//! Orb's `reads` or `writes`, reaches a host the Orb wasn't granted,
//! writes an instruction surface, runs a command on a computer without a
//! sandbox, takes the first action on a site in the browser, or installs a
//! plugin the AI built that reaches past the workspace. After a
//! run read a web page or a web search's results, `noura__remember` is
//! consequential too, and so is a fetch of an address that appeared
//! nowhere in the run's chat, or that carries text the run read from the
//! workspace.
//!
//! This module does no IO: the run's driver gathers each call's
//! [`Facts`] and the run's [`Context`], and the answer it gets is a
//! [`Decision`].

use crate::i18n::messages::PLUGIN_WANTS;
use jiff::{Timestamp, ToSpan, tz::TimeZone};
use workspace_format::{
    grants::{Digest, Record, Scope, Subject},
    orb::{ApprovalMode, Capabilities, EVERYTHING, tag_frame},
};

/// The tag that frames a call's arguments in their hash.
pub const ARGUMENTS_TAG: &str = "noura.call.arguments.v1";

/// How many denials in a row end a run.
pub const DENIALS: u32 = 3;

/// What a tool declares it does beyond answering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Effect {
    /// It only reads.
    Read,
    /// It changes the workspace, and the run's undo can take it back.
    Change,
    /// It reaches past the workspace or can't be taken back.
    External,
    /// It may charge a card or an account.
    Spend,
}

/// A call's class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    Read,
    Reversible,
    Consequential,
}

/// Where a plugin the AI built reaches past its own pages and objects.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PluginReach {
    /// It connects to these hosts.
    Hosts(Vec<String>),
    /// It sends content to your AI providers and runs your Orbs.
    Ai,
    Speech,
    Paste,
    /// It runs commands of these plugins, by their IDs.
    Commands(Vec<String>),
    /// It reads the whole workspace, though its Orb reads only a part.
    Workspace,
    /// It keeps objects of its own, though its Orb changes only a part.
    OwnFiles,
    /// It reads and writes files, in a workspace with folders that
    /// only some members read.
    Shares,
    /// It takes over a type that this many files here have already.
    Existing(usize),
}

/// A plugin the AI built and wants to install, as a question names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PluginBuild {
    pub id: String,
    pub name: String,
    /// The build's digest, so an answer counts for these bytes alone.
    pub build: String,
    /// It updates an installed plugin.
    pub updates: bool,
    /// It asks unless the Orb has Full access, though an update may reach
    /// nowhere new.
    pub asks: bool,
    /// Where it reaches that the installed version doesn't.
    pub reaches: Vec<PluginReach>,
    /// What else it may do that matters for the answer, one line each.
    pub notes: Vec<String>,
}

impl PluginBuild {
    /// What the question says: where the plugin reaches, or only that it
    /// installs. [`crate::i18n::Lang::action`] translates it.
    fn action(&self) -> String {
        // A name can read as a sentence, so it stands in quotation marks,
        // which no name holds.
        let name = format!("\u{201c}{}\u{201d}", self.name);
        if self.reaches.is_empty() {
            return if self.updates {
                format!("Update {name}?")
            } else {
                format!("Install {name}?")
            };
        }
        let wants: Vec<String> = self
            .reaches
            .iter()
            .map(|reach| match reach {
                PluginReach::Hosts(hosts) => format!("connect to {}", listed(hosts)),
                PluginReach::Ai => "use your AI providers and Orbs".to_owned(),
                PluginReach::Speech => "record your microphone and computer audio".to_owned(),
                PluginReach::Paste => "paste into other apps".to_owned(),
                PluginReach::Commands(plugins) => {
                    format!("run commands of {}", listed(plugins))
                }
                PluginReach::Workspace => "read your whole workspace".to_owned(),
                PluginReach::OwnFiles => "add, change and trash its own files".to_owned(),
                PluginReach::Shares => "read and write files in this workspace".to_owned(),
                PluginReach::Existing(1) => "change 1 file that is already here".to_owned(),
                PluginReach::Existing(count) => {
                    format!("change {count} files that are already here")
                }
            })
            .collect();
        format!("{name}{PLUGIN_WANTS}{}", listed(&wants))
    }
}

/// `parts` in a sentence: `a`, `a and b`, or `a, b and c`.
fn listed(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Something a call touches that the kernel knows of before it runs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Touch {
    /// It reads this file, outside the Orb's `reads`.
    ReadOutside(String),
    /// It changes this path, outside the Orb's `writes`.
    WriteOutside(String),
    /// It deletes this path.
    Delete(String),
    /// It sends data to this host, which the Orb's `network` doesn't
    /// list.
    Host(String),
    /// It writes this instruction surface: an Orb's file, its memory, an
    /// `AGENTS.md` or a skill.
    InstructionSurface(String),
    /// It runs this command line.
    Command(String),
    /// It's the Orb's first action on this site in its browser.
    Site(String),
    /// It adds to the Orb's memory.
    Memory,
    /// It fetches this address, which appeared nowhere in the run's chat:
    /// the model built it or changed it.
    UnseenUrl(String),
    /// It fetches the address in the first place, which carries the text
    /// in the second, text the run read from the workspace.
    CarriesText(String, String),
    /// A web search after untrusted content whose query carries workspace
    /// text: the query, the service that receives it and its host.
    Search {
        query: String,
        service: String,
        host: String,
    },
    /// A browser action or a plugin call carrying workspace text after
    /// untrusted content: its site and the service or plugin that receives it.
    SendsText { site: String, to: String },
    /// A command's connection to a host after untrusted content, or to a
    /// host name that carries workspace text.
    TaintedHost { host: String, carries: bool },
    /// A change after the run read a restricted folder, to a file that
    /// more members read: the file, or nothing when Noura can't tell which
    /// one, then the restricted files and the members who can't read them.
    ShareText {
        path: String,
        source: String,
        readers: Vec<String>,
    },
    /// It installs this plugin, which the AI built.
    Plugin(Box<PluginBuild>),
    /// It calls this tool of a connected MCP server.
    Server(Box<ServerCall>),
}

/// A call to a tool of an MCP server you connected.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerCall {
    /// The server's ID, and the name you gave it.
    pub server: String,
    pub name: String,
    pub tool: String,
    /// The hash of the tool's definition, which an approval binds to.
    pub definition: String,
    /// The server says that the tool only reads.
    pub read_only: bool,
    /// You accepted the tool as it's defined now, with its server or by
    /// allowing a call.
    pub accepted: bool,
    /// Its arguments carry workspace text.
    pub carries: bool,
}

/// What the kernel knows of a call before it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// What the tool declares, or none when it declares nothing.
    pub effect: Option<Effect>,
    pub touches: Vec<Touch>,
}

/// What the run and the device add to a call's class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context {
    /// The run read a web page or a web search's results.
    pub tainted: bool,
    /// This computer can run commands in the sandbox.
    pub sandbox: bool,
}

/// How an Orb asks: its approval mode and whether it has Full access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mode {
    pub approval: ApprovalMode,
    pub full_access: bool,
}

/// Why a call asks.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Reason {
    /// The tool declares no effect.
    Undeclared,
    /// The tool reaches past the workspace or can't be taken back.
    External,
    /// It may charge a card or an account.
    Spend,
    Delete(String),
    ReadOutside(String),
    WriteOutside(String),
    NewHost(String),
    InstructionSurface(String),
    /// A command, on a computer without a sandbox.
    NoSandbox(String),
    FirstOnSite(String),
    /// Adding to its memory, after the run read untrusted content.
    Remember,
    /// Fetching an address that appeared nowhere in the run's chat, after
    /// the run read untrusted content.
    UnseenUrl(String),
    /// Fetching an address that carries text the run read from the
    /// workspace, after the run read untrusted content: the address, then
    /// the text.
    CarriesText(String, String),
    /// A search after untrusted content whose query carries workspace text.
    Search {
        query: String,
        service: String,
        host: String,
    },
    /// A browser action or plugin call carrying workspace text after
    /// untrusted content, to `to` on `site`.
    SendsText {
        site: String,
        to: String,
    },
    /// A command connecting to `host` after untrusted content, or one whose
    /// host name carries workspace text.
    TaintedHost {
        host: String,
        carries: bool,
    },
    /// Changing a file that members read who can't read what the run read.
    ShareText {
        path: String,
        source: String,
        readers: Vec<String>,
    },
    /// Installing a plugin the AI built, or giving one more.
    Plugin(Box<PluginBuild>),
    /// A routine the Orb suggests for itself: its title, its schedule in
    /// words, and the trigger that goes in its file.
    Routine {
        title: String,
        words: String,
        trigger: String,
    },
    /// A tool of an MCP server that may change something outside Noura,
    /// that you haven't seen as it is now, or that gets workspace text
    /// after untrusted content.
    Server(Box<ServerCall>),
    /// A reversible change, while the Orb asks before changes.
    AskMode,
}

/// Whether a call runs as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Runs,
    Asks(Reason),
}

/// Noura's own core tools, by their bare names, and what each declares.
pub const KERNEL_TOOLS: &[(&str, Effect)] = &[
    ("search", Effect::Read),
    ("list", Effect::Read),
    ("read", Effect::Read),
    ("write", Effect::Change),
    ("edit", Effect::Change),
    // Staging a self-extension proposal writes nothing until you approve it.
    ("propose_change", Effect::Read),
    // Undo run removes the plugin a run added.
    ("install_plugin", Effect::Change),
    // Suggesting a routine asks you itself, in every mode, and changes
    // nothing until you allow it.
    ("suggest_routine", Effect::Read),
    // A question only waits for you and changes no workspace file.
    ("ask", Effect::Read),
    ("web_search", Effect::Read),
    ("web_fetch", Effect::Read),
    // A command changes what its stage's write-back brings back, which
    // the run's undo takes back; following one only reads.
    ("bash", Effect::Change),
    ("bash_poll", Effect::Read),
    // The browser's tools read pages. Acting on a page asks by its site
    // (`Touch::Site`), and opening a page by its address
    // (`Touch::UnseenUrl`), as each call's facts say.
    ("browser_open", Effect::Read),
    ("browser_snapshot", Effect::Read),
    ("browser_click", Effect::Read),
    ("browser_type", Effect::Read),
    ("browser_select", Effect::Read),
    ("browser_press", Effect::Read),
    ("browser_scroll", Effect::Read),
    ("browser_back", Effect::Read),
    ("browser_tabs", Effect::Read),
    ("browser_screenshot", Effect::Read),
    ("browser_upload", Effect::Read),
    // Reach MCP servers and plugins' tools on demand, in a run without
    // `bash`. A call to a plugin's tool goes by that tool's own effect.
    ("mcp_search", Effect::Read),
    ("mcp_call", Effect::External),
];

/// What Noura's own tool `tool` declares.
pub fn kernel_effect(tool: &str) -> Option<Effect> {
    KERNEL_TOOLS
        .iter()
        .find(|(name, _)| *name == tool)
        .map(|(_, effect)| *effect)
}

/// What a plugin's tool counts as declaring: a read only when you
/// approved it as one with its plugin, and a read it claims otherwise as
/// a change.
pub fn plugin_effect(
    approved_read_only: bool,
    effect: Option<plugin_host::ToolEffect>,
) -> Option<Effect> {
    use plugin_host::ToolEffect;
    if approved_read_only {
        return Some(Effect::Read);
    }
    effect.map(|effect| match effect {
        ToolEffect::Read | ToolEffect::Change => Effect::Change,
        ToolEffect::External => Effect::External,
        ToolEffect::Spend => Effect::Spend,
    })
}

/// What a change that a command's write-back held touches, for the gate
/// of the call that ran the command: a removal deletes, and a write
/// outside the Orb's `writes` or to its memory or heartbeat changes what
/// it names. Each then asks through the same approval records as a tool
/// call, and runs at once under Full access.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn held_change_facts(
    change: &local_core::HeldChange,
    shares: Option<(String, Vec<String>)>,
) -> Facts {
    use local_core::HoldReason;
    let path = change.path.clone();
    let touch = match change.reason {
        HoldReason::Delete => Touch::Delete(path),
        HoldReason::WriteOutside => Touch::WriteOutside(path),
        HoldReason::InstructionSurface => Touch::InstructionSurface(path),
        HoldReason::SharesText => {
            let (source, readers) = shares.unwrap_or_default();
            Touch::ShareText {
                path,
                source,
                readers,
            }
        }
    };
    Facts {
        effect: Some(Effect::Change),
        touches: vec![touch],
    }
}

/// Why `facts` make a call consequential, the most specific first, or
/// none when they don't.
pub fn reasons(facts: &Facts, context: Context) -> Vec<Reason> {
    let mut reasons = Vec::new();
    for touch in &facts.touches {
        let reason = match touch {
            Touch::ReadOutside(path) => Some(Reason::ReadOutside(path.clone())),
            Touch::WriteOutside(path) => Some(Reason::WriteOutside(path.clone())),
            Touch::Delete(path) => Some(Reason::Delete(path.clone())),
            Touch::Host(host) => Some(Reason::NewHost(host.clone())),
            Touch::InstructionSurface(path) => Some(Reason::InstructionSurface(path.clone())),
            Touch::Command(line) => (!context.sandbox).then(|| Reason::NoSandbox(line.clone())),
            Touch::Site(site) => Some(Reason::FirstOnSite(site.clone())),
            Touch::Memory => context.tainted.then_some(Reason::Remember),
            Touch::UnseenUrl(url) => context.tainted.then(|| Reason::UnseenUrl(url.clone())),
            Touch::CarriesText(url, text) => context
                .tainted
                .then(|| Reason::CarriesText(url.clone(), text.clone())),
            Touch::Search {
                query,
                service,
                host,
            } => context.tainted.then(|| Reason::Search {
                query: query.clone(),
                service: service.clone(),
                host: host.clone(),
            }),
            Touch::SendsText { site, to } => context.tainted.then(|| Reason::SendsText {
                site: site.clone(),
                to: to.clone(),
            }),
            Touch::TaintedHost { host, carries } => {
                (context.tainted || *carries).then(|| Reason::TaintedHost {
                    host: host.clone(),
                    carries: *carries,
                })
            }
            Touch::ShareText {
                path,
                source,
                readers,
            } => Some(Reason::ShareText {
                path: path.clone(),
                source: source.clone(),
                readers: readers.clone(),
            }),
            Touch::Plugin(build) => build.asks.then(|| Reason::Plugin(build.clone())),
            Touch::Server(call) => {
                let sends = context.tainted && call.carries;
                (!call.read_only || !call.accepted || sends).then(|| {
                    Reason::Server(Box::new(ServerCall {
                        carries: sends,
                        ..(**call).clone()
                    }))
                })
            }
        };
        if let Some(reason) = reason
            && !reasons.contains(&reason)
        {
            reasons.push(reason);
        }
    }
    match facts.effect {
        Some(Effect::Read | Effect::Change) => {}
        Some(Effect::External) => reasons.push(Reason::External),
        Some(Effect::Spend) => reasons.push(Reason::Spend),
        None => reasons.push(Reason::Undeclared),
    }
    reasons
}

/// The class of a call with `facts` in `context`.
pub fn class(facts: &Facts, context: Context) -> Class {
    if !reasons(facts, context).is_empty() {
        return Class::Consequential;
    }
    match facts.effect {
        Some(Effect::Read) => Class::Read,
        _ => Class::Reversible,
    }
}

/// Whether a call with `facts` runs in `context` for an Orb that asks as
/// `mode` says. Full access runs everything but spending money.
pub fn decide(facts: &Facts, context: Context, mode: Mode) -> Decision {
    let reasons = reasons(facts, context);
    if reasons.contains(&Reason::Spend) {
        return Decision::Asks(Reason::Spend);
    }
    if mode.full_access {
        return Decision::Runs;
    }
    if let Some(reason) = reasons.into_iter().next() {
        return Decision::Asks(reason);
    }
    match (class(facts, context), mode.approval) {
        (Class::Reversible, ApprovalMode::Ask) => Decision::Asks(Reason::AskMode),
        _ => Decision::Runs,
    }
}

/// How a tool's name reads in an approval: its plugin's name, the tool's
/// own name and the words its manifest gives for asking, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolWords {
    pub plugin_name: String,
    pub tool: String,
    /// What the manifest says to ask with, such as "Send an email to
    /// {to}", with the arguments filled in.
    pub ask: Option<String>,
}

/// The action an approval names, in the kernel's words, never the
/// model's.
pub fn action(reason: &Reason, tool: &ToolWords) -> String {
    match reason {
        Reason::NewHost(host) => format!("Reach {host}"),
        Reason::Delete(path) => format!("Delete {path}"),
        Reason::WriteOutside(path) | Reason::InstructionSurface(path) => {
            format!("Change {path}")
        }
        Reason::ReadOutside(path) => format!("Read {path}"),
        Reason::NoSandbox(line) => format!("Run {line}"),
        Reason::FirstOnSite(site) => tool.ask.clone().unwrap_or_else(|| format!("Use {site}")),
        Reason::UnseenUrl(url) | Reason::CarriesText(url, _) => format!("Open {}", host_of(url)),
        Reason::Search { query, .. } => format!("Search the web for \"{query}\""),
        Reason::SendsText { .. } => tool
            .ask
            .clone()
            .unwrap_or_else(|| format!("Use {}: {}", tool.plugin_name, tool.tool)),
        Reason::TaintedHost { host, .. } => format!("Reach {host}"),
        Reason::ShareText { path, .. } if !path.is_empty() => format!("Change {path}"),
        Reason::Remember => "Add to its memory".to_owned(),
        Reason::Plugin(build) => build.action(),
        Reason::Routine { title, words, .. } => {
            if title.is_empty() {
                format!("Add a routine: {words}")
            } else {
                format!("Add a routine: {title} \u{b7} {words}")
            }
        }
        Reason::Server(call) => format!("Use {}: {}", call.name, call.tool),
        Reason::Undeclared
        | Reason::External
        | Reason::Spend
        | Reason::AskMode
        | Reason::ShareText { .. } => tool
            .ask
            .clone()
            .unwrap_or_else(|| format!("Use {}: {}", tool.plugin_name, tool.tool)),
    }
}

/// The host an address names, as an approval's title shows it, or the
/// address up to its path when it names none.
pub fn host_of(url: &str) -> String {
    if let Ok(parsed) = url::Url::parse(url)
        && let Some(host) = parsed.host_str()
    {
        return host.to_owned();
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_owned()
}

/// How the target of a question about a plugin the AI built starts.
pub(crate) const PLUGIN_TARGET: &str = "plugin ";

/// What a reason is about, which This run, 1 hour and Today approve for
/// every call of the same tool: a host, a path, a site, an address, a
/// command, or the tool itself.
pub fn target(reason: &Reason) -> String {
    match reason {
        Reason::NewHost(host) => format!("host {host}"),
        Reason::Delete(path) => format!("delete {path}"),
        Reason::ReadOutside(path) => format!("read {path}"),
        Reason::WriteOutside(path) | Reason::InstructionSurface(path) => {
            format!("write {path}")
        }
        Reason::NoSandbox(line) => format!("command {line}"),
        Reason::FirstOnSite(site) => format!("site {site}"),
        Reason::UnseenUrl(url) | Reason::CarriesText(url, _) => format!("url {url}"),
        Reason::Search { host, .. } => format!("site {host}"),
        Reason::SendsText { site, .. } => format!("site {site}"),
        Reason::TaintedHost { host, .. } => format!("tainted host {host}"),
        // One answer covers every file, until the run reads another
        // restricted folder.
        Reason::ShareText {
            source, readers, ..
        } => format!("share {source} with {}", readers.join(", ")),
        Reason::Remember => "memory".to_owned(),
        Reason::Plugin(build) => format!("{PLUGIN_TARGET}{} {}", build.id, build.build),
        Reason::Routine { trigger, .. } => format!("routine {trigger}"),
        // Approving one tool approves no other, nor the same one once its
        // definition changes or it's to get workspace text.
        Reason::Server(call) => format!(
            "server tool {}/{} {}{}",
            call.server,
            call.tool,
            call.definition,
            if call.carries {
                " with workspace text"
            } else {
                ""
            }
        ),
        Reason::Undeclared | Reason::External | Reason::Spend | Reason::AskMode => {
            "tool".to_owned()
        }
    }
}

/// The tool an approval record names for a call of `tool` that asks for
/// `reason`: a site's first action names the browser as a whole, so This
/// run, 1 hour and Today cover every browser action on the site.
pub fn record_tool(reason: &Reason, tool: &str) -> String {
    match reason {
        Reason::FirstOnSite(_) => "browser".to_owned(),
        Reason::TaintedHost { .. } => "bash".to_owned(),
        _ => tool.to_owned(),
    }
}

/// How long one answer to an approval counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApprovalScope {
    /// This call, bound to a hash of its arguments.
    Once,
    /// Calls of the same tool to the same target until the run ends.
    Run,
    /// The same, for an hour.
    Hour,
    /// The same, until midnight where you are.
    Today,
    /// Added to the Orb's file, with a new grant.
    Always,
}

impl ApprovalScope {
    /// The scope's label.
    pub fn label(self) -> &'static str {
        self.label_in(crate::i18n::Lang::En)
    }

    /// The scope's label, localized for `lang`.
    pub fn label_in(self, lang: crate::i18n::Lang) -> &'static str {
        match self {
            Self::Once => lang.pick("Once", "Une fois", "Una vez"),
            Self::Run => lang.pick("This run", "Cette exécution", "Esta ejecución"),
            Self::Hour => lang.pick("1 hour", "1 heure", "1 hora"),
            Self::Today => lang.pick("Today", "Aujourd'hui", "Hoy"),
            Self::Always => lang.pick("Always", "Toujours", "Siempre"),
        }
    }
}

/// The scopes an approval for `reason` offers. Always shows only when
/// the reason names something the Orb's file can hold, a host or a path,
/// and `holds` says the Orb's file can hold it: the Orb has a file, and a
/// path is an object's, since `reads` and `writes` link to objects.
pub fn scopes(reason: &Reason, holds: bool) -> Vec<ApprovalScope> {
    // One answer covers one build of a plugin or one routine, so no longer
    // scope helps.
    if matches!(reason, Reason::Plugin(_) | Reason::Routine { .. }) {
        return vec![ApprovalScope::Once];
    }
    let mut scopes = vec![
        ApprovalScope::Once,
        ApprovalScope::Run,
        ApprovalScope::Hour,
        ApprovalScope::Today,
    ];
    if holds && widens(reason).is_some() {
        scopes.push(ApprovalScope::Always);
    }
    scopes
}

/// The capability field Always adds to for `reason`, and the entry: a
/// host, or the path, which the kernel turns into a link for the Orb's
/// file.
pub fn widens(reason: &Reason) -> Option<(&'static str, String)> {
    match reason {
        Reason::NewHost(host) | Reason::FirstOnSite(host) => Some(("network", host.clone())),
        Reason::UnseenUrl(url) | Reason::CarriesText(url, _) => {
            Some(("network", site_of(url).unwrap_or_else(|| host_of(url))))
        }
        Reason::Search { host, .. } => Some(("network", host.clone())),
        Reason::SendsText { site, .. } => Some(("network", site.clone())),
        Reason::TaintedHost { host, carries } => (!carries).then(|| ("network", host.clone())),
        Reason::ReadOutside(path) => Some(("reads", path.clone())),
        Reason::WriteOutside(path) => Some(("writes", path.clone())),
        _ => None,
    }
}

/// `capabilities` with `entry` added to `field`, as Always signs them.
pub fn widened(capabilities: &Capabilities, field: &str, entry: &str) -> Capabilities {
    let mut wider = capabilities.clone();
    let list = match field {
        "network" => &mut wider.network,
        "reads" => &mut wider.reads,
        _ => &mut wider.writes,
    };
    // `reads` empty already means the whole workspace, and `writes`
    // holding everything already covers the entry.
    let covered = (field == "reads" && list.is_empty())
        || (field == "writes" && list.iter().any(|known| known == EVERYTHING));
    if !covered && !list.iter().any(|known| known == entry) {
        list.push(entry.to_owned());
        list.sort();
    }
    wider
}

/// When an approval answered with `scope` at `now` ends, for the scopes
/// that end at a time: an hour on, or midnight in `zone`.
pub fn until(scope: ApprovalScope, now: Timestamp, zone: &TimeZone) -> Option<Timestamp> {
    match scope {
        ApprovalScope::Hour => {
            let end = now.checked_add(1.hour()).ok()?;
            // Records hold whole seconds.
            Timestamp::from_second(end.as_second()).ok()
        }
        ApprovalScope::Today => {
            let today = now.to_zoned(zone.clone()).date();
            let midnight = today.tomorrow().ok()?.to_zoned(zone.clone()).ok()?;
            Some(midnight.timestamp())
        }
        ApprovalScope::Once | ApprovalScope::Run | ApprovalScope::Always => None,
    }
}

/// The hash a Once approval binds to: BLAKE3 over [`ARGUMENTS_TAG`],
/// framed as tags are, then the call's arguments as its chat holds them.
pub fn arguments_hash(arguments: &str) -> Digest {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&tag_frame(ARGUMENTS_TAG));
    hasher.update(arguments.as_bytes());
    Digest(*hasher.finalize().as_bytes())
}

/// A call that waits for your answer, as approval records name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub orb: String,
    pub run: String,
    pub call: String,
    /// The tool's name as the model sees it.
    pub tool: String,
    /// See [`target`].
    pub target: String,
    pub arguments: Digest,
}

/// Whether the call approval `record` approves `asked` at `now`: Once for
/// the same call with the same arguments, This run for the same tool and
/// target in the same run, and a timed one for the same tool and target
/// in any run of the same Orb until its time. The caller checks the
/// signature and the workspace.
pub fn approves(record: &Record, asked: &Asked, now: Timestamp) -> bool {
    let Subject::Call {
        orb,
        run,
        call,
        tool,
        target,
        arguments,
    } = &record.subject
    else {
        return false;
    };
    if *orb != asked.orb || *tool != asked.tool {
        return false;
    }
    match record.scope {
        Scope::Once => *run == asked.run && *call == asked.call && *arguments == asked.arguments,
        Scope::Run => *run == asked.run && *target == asked.target,
        Scope::Until(end) => now < end && *target == asked.target,
        Scope::Always | Scope::Revoked | Scope::Denied => false,
    }
}

/// Whether the call approval `record` durably denies `asked`: `scope: denied`
/// for the same Orb, run, call, tool, target and arguments hash.
pub fn denies(record: &Record, asked: &Asked) -> bool {
    let Subject::Call {
        orb,
        run,
        call,
        tool,
        target,
        arguments,
    } = &record.subject
    else {
        return false;
    };
    record.scope == Scope::Denied
        && *orb == asked.orb
        && *run == asked.run
        && *call == asked.call
        && *tool == asked.tool
        && *target == asked.target
        && *arguments == asked.arguments
}

/// The fewest normalized characters a stretch shared with workspace text
/// needs to count.
pub const WORKSPACE_TEXT: usize = 12;

/// The fewest characters an opaque base64 or hex token needs to count as
/// workspace text.
pub const OPAQUE_TOKEN: usize = 24;

/// One stretch of outgoing text that carries workspace text, with its byte
/// range in the outgoing text as written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TextSpan {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// The stretches of `outgoing` that carry workspace text from `private`, as
/// a table test in `tests/it/approvals.rs` checks. `trusted` is your own
/// messages to the run and `untrusted` is the text of untrusted results:
/// a stretch that appears in either doesn't count. Encoded forms of
/// workspace text (percent-encoding, base64, base64url, hex and punycode)
/// count, and so do opaque base64 or hex tokens of [`OPAQUE_TOKEN`]
/// characters or more that decode to nothing in `trusted`.
pub fn workspace_text(
    outgoing: &str,
    private: &str,
    trusted: &str,
    untrusted: &str,
) -> Vec<TextSpan> {
    let mut spans = direct_spans(outgoing, private, trusted, untrusted);
    for (start, end, decoded) in decoded_tokens(outgoing) {
        for _span in direct_spans(&decoded, private, trusted, untrusted) {
            spans.push(TextSpan {
                start,
                end,
                text: outgoing[start..end].to_owned(),
            });
        }
    }
    for (start, end) in opaque_tokens(outgoing, trusted, untrusted) {
        spans.push(TextSpan {
            start,
            end,
            text: outgoing[start..end].to_owned(),
        });
    }
    for span in &mut spans {
        let raw = &outgoing[span.start..span.end];
        let trimmed = raw.trim_matches(|ch: char| !ch.is_alphanumeric());
        if trimmed.is_empty() {
            continue;
        }
        let offset = trimmed.as_ptr() as usize - raw.as_ptr() as usize;
        span.start += offset;
        span.end = span.start + trimmed.len();
        span.text = trimmed.to_owned();
    }
    spans.retain(|span| !span.text.is_empty());
    spans.sort_by_key(|span| (span.start, span.end));
    spans.dedup_by(|a, b| a.start == b.start && a.end == b.end);
    spans
}

/// [`workspace_text`] over several private sources, each named: returns the
/// matches, merged, and the source of the first match.
pub fn workspace_text_sources(
    outgoing: &str,
    private: &[(String, String)],
    trusted: &str,
    untrusted: &str,
) -> (Vec<TextSpan>, Option<String>) {
    let mut spans = Vec::new();
    let mut source = None;
    for (name, text) in private {
        let found = workspace_text(outgoing, text, trusted, untrusted);
        if !found.is_empty() && source.is_none() {
            source = Some(name.clone());
        }
        spans.extend(found);
    }
    spans.sort_by_key(|span| (span.start, span.end));
    spans.dedup_by(|a, b| a.start == b.start && a.end == b.end);
    (spans, source)
}

/// One character of normalized text, and the byte range of the outgoing
/// text it came from.
#[derive(Clone, Copy)]
struct NormChar {
    ch: char,
    start: usize,
    end: usize,
}

/// Normalize `text` for comparison: NFKC, case folding, and every run of
/// whitespace and punctuation collapsed to one space. Each normalized
/// character keeps the byte range of the text it came from.
fn normalize_mapped(text: &str) -> Vec<NormChar> {
    use unicode_normalization::UnicodeNormalization;
    let mut out: Vec<NormChar> = Vec::new();
    let mut pending_space: Option<(usize, usize)> = None;
    for (byte, original) in text.char_indices() {
        let end = byte + original.len_utf8();
        let folded = fold(original).nfkc().collect::<String>();
        for ch in folded.chars() {
            let separator = ch.is_whitespace() || !ch.is_alphanumeric();
            if separator {
                if pending_space.is_none() {
                    pending_space = Some((byte, end));
                } else if let Some((_, last)) = pending_space.as_mut() {
                    *last = end;
                }
                continue;
            }
            if let Some((start, last)) = pending_space.take()
                && !out.is_empty()
            {
                out.push(NormChar {
                    ch: ' ',
                    start,
                    end: last,
                });
            }
            out.push(NormChar {
                ch,
                start: byte,
                end,
            });
        }
    }
    out
}

/// Case folding for one character.
fn fold(ch: char) -> String {
    match ch {
        'ß' | 'ẞ' => "ss".to_owned(),
        'ς' => "σ".to_owned(),
        _ => ch.to_lowercase().collect(),
    }
}

/// The normalized text of `text`, without a map.
fn normalize(text: &str) -> String {
    normalize_mapped(text).into_iter().map(|c| c.ch).collect()
}

/// The byte range of `outgoing` covered by normalized characters `from`
/// through `to` exclusive, when `outgoing` was normalized with `map`.
fn original_range(map: &[NormChar], from: usize, to: usize) -> (usize, usize) {
    (map[from].start, map[to - 1].end)
}

/// Normalized shared stretches in `outgoing`. With `encoded`, the spans
/// cover the whole string as given (a decoded token already mapped to the
/// token by the caller).
fn direct_spans(outgoing: &str, private: &str, trusted: &str, untrusted: &str) -> Vec<TextSpan> {
    if private.is_empty() || outgoing.is_empty() {
        return Vec::new();
    }
    let map = normalize_mapped(outgoing);
    if map.len() < WORKSPACE_TEXT {
        return Vec::new();
    }
    let norm: String = map.iter().map(|c| c.ch).collect();
    let private = normalize(private);
    let trusted = normalize(trusted);
    let untrusted = normalize(untrusted);
    let chars: Vec<char> = norm.chars().collect();
    let mut matched = vec![false; chars.len()];
    for start in 0..=chars.len() - WORKSPACE_TEXT {
        let window: String = chars[start..start + WORKSPACE_TEXT].iter().collect();
        if private.contains(&window) && !trusted.contains(&window) && !untrusted.contains(&window) {
            for hit in &mut matched[start..start + WORKSPACE_TEXT] {
                *hit = true;
            }
        }
    }
    let mut spans = Vec::new();
    let mut at = 0;
    while at < matched.len() {
        if !matched[at] {
            at += 1;
            continue;
        }
        let start = at;
        while at < matched.len() && matched[at] {
            at += 1;
        }
        let (byte_start, byte_end) = original_range(&map, start, at);
        let text = outgoing[byte_start..byte_end].to_owned();
        spans.push(TextSpan {
            start: byte_start,
            end: byte_end,
            text,
        });
    }
    spans
}

/// The tokens of `outgoing` that decode as percent-encoding, base64,
/// base64url, hex or punycode, with the byte range of the token in
/// `outgoing` and the decoded text.
fn decoded_tokens(outgoing: &str) -> Vec<(usize, usize, String)> {
    let mut found = Vec::new();
    let mut see = |start: usize, end: usize, decoded: String| {
        if !decoded.is_empty() && decoded != outgoing[start..end] {
            found.push((start, end, decoded));
        }
    };
    for (start, end) in token_spans(outgoing) {
        let raw = &outgoing[start..end];
        if raw.contains('%') {
            see(start, end, percent_decode(raw, false));
        }
        if let Some(decoded) = base64_decode(raw, false) {
            see(start, end, decoded);
        }
        if let Some(decoded) = base64_decode(raw, true) {
            see(start, end, decoded);
        }
        if let Some(decoded) = hex_decode(raw) {
            see(start, end, decoded);
        }
        if raw.to_ascii_lowercase().contains("xn--") {
            see(start, end, punycode_decode(raw));
        }
    }
    found
}

/// Tokens of `outgoing`, split on whitespace and separators that end a
/// token in an address, a query or arguments.
fn token_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    for (at, ch) in text.char_indices() {
        let separator = ch.is_whitespace()
            || matches!(
                ch,
                '&' | '='
                    | '/'
                    | '?'
                    | '#'
                    | ':'
                    | ','
                    | ';'
                    | '"'
                    | '\''
                    | '<'
                    | '>'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '\\'
            );
        match (separator, start) {
            (false, None) => start = Some(at),
            (true, Some(begin)) => {
                if begin < at {
                    spans.push((begin, at));
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(begin) = start {
        spans.push((begin, text.len()));
    }
    spans
}

/// Percent-decoding `text`, with `+` as a space when `form` says so.
pub(crate) fn percent_decoded(text: &str, form: bool) -> String {
    percent_decode(text, form)
}

/// Percent-decoding, with `+` as a space when `form` says so.
fn percent_decode(text: &str, form: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'%'
            && let Some(hex) = text.get(at + 1..at + 3)
            && let Ok(value) = u8::from_str_radix(hex, 16)
        {
            out.push(value);
            at += 3;
            continue;
        }
        out.push(if form && byte == b'+' { b' ' } else { byte });
        at += 1;
    }
    String::from_utf8(out).ok().unwrap_or_default()
}

/// Base64 decoding, standard or URL-safe, accepting missing padding.
fn base64_decode(text: &str, url_safe: bool) -> Option<String> {
    use base64::Engine as _;
    let alphabet_ok = text.chars().all(|ch| {
        ch.is_ascii_alphanumeric()
            || ch == '='
            || if url_safe {
                ch == '-' || ch == '_'
            } else {
                ch == '+' || ch == '/'
            }
    });
    if !alphabet_ok || text.len() < 8 || text.chars().all(|ch| ch == '=') {
        return None;
    }
    let mut padded = text.trim_end_matches('=').to_owned();
    while !padded.len().is_multiple_of(4) {
        padded.push('=');
    }
    let bytes = if url_safe {
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(padded.trim_end_matches('='))
            .ok()?
    } else {
        base64::engine::general_purpose::STANDARD
            .decode(&padded)
            .ok()?
    };
    String::from_utf8(bytes).ok()
}

/// Hex decoding to UTF-8.
fn hex_decode(text: &str) -> Option<String> {
    if text.len() < 8
        || !text.len().is_multiple_of(2)
        || !text.chars().all(|ch| ch.is_ascii_hexdigit())
    {
        return None;
    }
    let bytes: Vec<u8> = (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect::<Option<Vec<_>>>()?;
    String::from_utf8(bytes).ok()
}

/// Punycode decoding for `xn--` labels and text.
fn punycode_decode(text: &str) -> String {
    let mut out = String::new();
    for (index, part) in text.split(['.', '/', '?', '=', '&', ':']).enumerate() {
        if index > 0 {
            // Keep separators out; the normalized matcher collapses them.
            out.push(' ');
        }
        let lower = part.to_ascii_lowercase();
        if let Some(encoded) = lower.strip_prefix("xn--") {
            if let Some(decoded) = decode_punycode_label(encoded) {
                out.push_str(&decoded);
            } else {
                out.push_str(part);
            }
        } else {
            out.push_str(part);
        }
    }
    out
}

/// RFC 3492 punycode decoding of one label after its `xn--` prefix.
fn decode_punycode_label(input: &str) -> Option<String> {
    let mut output: Vec<char> = input
        .rsplit_once('-')
        .map(|(basic, _)| basic.chars().collect())
        .unwrap_or_default();
    let rest = input.rsplit_once('-').map_or(input, |(_, rest)| rest);
    let (mut n, mut i, mut bias) = (128u32, 0u32, 72u32);
    let bytes = rest.as_bytes();
    let mut at = 0;
    if rest.is_empty() {
        return Some(output.into_iter().collect());
    }
    while at < bytes.len() {
        let old_i = i;
        let mut w = 1u32;
        let mut k = 36u32;
        loop {
            let digit = *bytes.get(at)?;
            at += 1;
            let digit = match digit {
                b'a'..=b'z' => u32::from(digit - b'a'),
                b'A'..=b'Z' => u32::from(digit - b'A'),
                b'0'..=b'9' => u32::from(digit - b'0') + 26,
                _ => return None,
            };
            i = i.checked_add(digit.checked_mul(w)?)?;
            let t = if k <= bias {
                1
            } else if k >= bias + 26 {
                26
            } else {
                k - bias
            };
            if digit < t {
                break;
            }
            w = w.checked_mul(36 - t)?;
            k += 36;
        }
        let out_len = output.len() as u32 + 1;
        bias = adapt(i - old_i, out_len, old_i == 0);
        n = n.checked_add(i / out_len)?;
        i %= out_len;
        let ch = char::from_u32(n)?;
        output.insert(i as usize, ch);
        i += 1;
    }
    Some(output.into_iter().collect())
}

fn adapt(mut delta: u32, num_points: u32, first: bool) -> u32 {
    delta = if first { delta / 700 } else { delta / 2 };
    delta += delta / num_points;
    let mut k = 0;
    while delta > ((36 - 1) * 26) / 2 {
        delta /= 36 - 1;
        k += 36;
    }
    k + (((36 - 1 + 1) * delta) / (delta + 38))
}

/// Opaque tokens of [`OPAQUE_TOKEN`] characters or more from the base64 or
/// hex alphabet that decode to nothing in `trusted`.
fn opaque_tokens(text: &str, trusted: &str, untrusted: &str) -> Vec<(usize, usize)> {
    let trusted_norm = normalize(trusted);
    let untrusted_norm = normalize(untrusted);
    let mut spans = Vec::new();
    for (start, end) in token_spans(text) {
        let token = &text[start..end];
        if token.len() < OPAQUE_TOKEN {
            continue;
        }
        let base64ish = token
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '/' | '=' | '-' | '_'));
        let hexish = token.chars().all(|ch| ch.is_ascii_hexdigit());
        if !base64ish && !hexish {
            continue;
        }
        let decoded = base64_decode(token, false)
            .or_else(|| base64_decode(token, true))
            .or_else(|| hex_decode(token));
        let token_norm = normalize(token);
        if trusted.contains(token)
            || trusted_norm.contains(&token_norm)
            || untrusted.contains(token)
            || untrusted_norm.contains(&token_norm)
        {
            continue;
        }
        if let Some(decoded) = decoded
            && !decoded.is_empty()
        {
            let decoded_norm = normalize(&decoded);
            if trusted_norm.contains(&decoded_norm) || untrusted_norm.contains(&decoded_norm) {
                continue;
            }
        }
        spans.push((start, end));
    }
    spans
}

/// The registrable domain of `url` by the public suffix list, or its host
/// when it has none.
pub fn site_of(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host()?;
    let name = match host {
        url::Host::Domain(name) => name.trim_end_matches('.').to_ascii_lowercase(),
        url::Host::Ipv4(address) => return Some(address.to_string()),
        url::Host::Ipv6(address) => return Some(address.to_string()),
    };
    Some(psl::domain_str(&name).map(str::to_owned).unwrap_or(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTO: Mode = Mode {
        approval: ApprovalMode::Auto,
        full_access: false,
    };
    const CLEAN: Context = Context {
        tainted: false,
        sandbox: true,
    };

    #[test]
    fn spending_asks_even_with_full_access() {
        let facts = Facts {
            effect: Some(Effect::Spend),
            touches: vec![Touch::Delete("Notes/A.md".to_owned())],
        };
        let full = Mode {
            full_access: true,
            ..AUTO
        };
        assert_eq!(decide(&facts, CLEAN, full), Decision::Asks(Reason::Spend));
    }

    #[test]
    fn today_ends_at_local_midnight() {
        let zone = TimeZone::get("America/Toronto").unwrap();
        let now: Timestamp = "2026-12-13T15:30:00Z".parse().unwrap();
        assert_eq!(
            until(ApprovalScope::Today, now, &zone).unwrap().to_string(),
            "2026-12-14T05:00:00Z"
        );
        assert_eq!(
            until(ApprovalScope::Hour, now, &zone).unwrap().to_string(),
            "2026-12-13T16:30:00Z"
        );
    }

    #[test]
    fn always_adds_the_target_once() {
        let caps = Capabilities {
            tools: Vec::new(),
            reads: vec!["Acme".to_owned()],
            writes: Vec::new(),
            triggers: Vec::new(),
            network: Vec::new(),
            connectors: Vec::new(),
            env: Vec::new(),
            code: false,
            browser: false,
            full_access: false,
            approval: ApprovalMode::Auto,
            provider: None,
        };
        let wider = widened(&caps, "network", "example.com");
        assert_eq!(wider.network, ["example.com"]);
        assert_eq!(widened(&wider, "network", "example.com"), wider);
        let read = widened(&caps, "reads", "Finance/Budget");
        assert_eq!(read.reads, ["Acme", "Finance/Budget"]);
    }
}
