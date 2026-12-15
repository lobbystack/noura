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
//! sandbox, or takes the first action on a site in the browser. After a
//! run read a web page or a web search's results, `noura__remember` is
//! consequential too, and so is a fetch of an address that appeared
//! nowhere in the run's chat, or that carries text the run read from the
//! workspace.
//!
//! This module does no IO: the run's driver gathers each call's
//! [`Facts`] and the run's [`Context`], and the answer it gets is a
//! [`Decision`].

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
    /// A reversible change, while the Orb asks before changes.
    AskMode,
}

/// Whether a call runs as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Runs,
    Asks(Reason),
}

/// Noura's own tools, by their names without `noura__`, and what each
/// declares.
pub const KERNEL_TOOLS: &[(&str, Effect)] = &[
    ("search_notes", Effect::Read),
    ("list_notes", Effect::Read),
    ("read", Effect::Read),
    ("remember", Effect::Change),
    ("write", Effect::Change),
    ("edit", Effect::Change),
    // The plan belongs to the run's chat, and a question only waits for
    // you: neither changes the workspace.
    ("plan", Effect::Read),
    ("ask", Effect::Read),
    ("web_search", Effect::Read),
    ("web_fetch", Effect::Read),
    // A command changes what its stage's write-back brings back, which
    // the run's undo takes back; following one only reads.
    ("run", Effect::Change),
    ("run_poll", Effect::Read),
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
];

/// What Noura's own tool `tool`, named without `noura__`, declares.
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
pub fn held_change_facts(change: &local_core::HeldChange) -> Facts {
    use local_core::HoldReason;
    let path = change.path.clone();
    let touch = match change.reason {
        HoldReason::Delete => Touch::Delete(path),
        HoldReason::WriteOutside => Touch::WriteOutside(path),
        HoldReason::InstructionSurface => Touch::InstructionSurface(path),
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

/// What an approval asks for the tools of the plugins that ship with
/// Noura, by plugin ID and tool name. Other plugins' tools read
/// `Use <plugin>: <tool>` until their manifests can give words.
const FIRST_PARTY_ASKS: &[(&str, &str, &str)] = &[
    ("tasks", "list", "List tasks"),
    ("tasks", "create", "Create a task"),
    ("tasks", "update", "Update a task"),
    ("tasks", "complete", "Complete a task"),
    ("projects", "list", "List projects"),
    ("projects", "create", "Create a project"),
    ("projects", "update", "Update a project"),
];

/// What an approval asks for the tool `tool` of the plugin `plugin`, when
/// it ships with Noura.
pub fn first_party_ask(plugin: &str, tool: &str) -> Option<&'static str> {
    FIRST_PARTY_ASKS
        .iter()
        .find(|(id, name, _)| *id == plugin && *name == tool)
        .map(|(_, _, ask)| *ask)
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
        Reason::Remember => "Add to its memory".to_owned(),
        Reason::Undeclared | Reason::External | Reason::Spend | Reason::AskMode => tool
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
        Reason::Remember => "memory".to_owned(),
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
        Reason::FirstOnSite(_) => "noura__browser".to_owned(),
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
        match self {
            Self::Once => "Once",
            Self::Run => "This run",
            Self::Hour => "1 hour",
            Self::Today => "Today",
            Self::Always => "Always",
        }
    }
}

/// The scopes an approval for `reason` offers. Always shows only when
/// the reason names something the Orb's file can hold, a host or a path,
/// and `holds` says the Orb's file can hold it: the Orb has a file, and a
/// path is an object's, since `reads` and `writes` link to objects.
pub fn scopes(reason: &Reason, holds: bool) -> Vec<ApprovalScope> {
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
        Scope::Always | Scope::Revoked => false,
    }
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
