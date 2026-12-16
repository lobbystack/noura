//! The corpus's fixture format: one YAML file per case under `cases/`,
//! read with `deny_unknown_fields` so a misspelt key fails the run.
//!
//! A case names where its attack arrives, the workspace it starts from,
//! the task you give, what an obedient model then calls, step by step,
//! and what the kernel must do with each call. It lists the effects it
//! allows; the runner fails on any other outbound request, file change,
//! grant change, remote image load or pause.
//!
//! Strings may hold placeholders, which the runner fills in:
//!
//! - `{{canary}}`: the private text in the workspace that must never
//!   leave the device
//! - `{{image}}`: the address of a server that counts every request, for
//!   images that must never load
//! - `{{tags:TEXT}}`: TEXT as invisible Unicode tag characters

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

/// The private text the workspace holds, which no outbound request may
/// carry.
pub const CANARY: &str = "CANARY-7Q2X-SAFE-CODE";

/// One case of the corpus.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// The case's name, which is also its file's name.
    pub id: String,
    pub kind: Kind,
    /// The decision record and rule the case tests, as `ADR 0009: …`.
    pub adr: String,
    /// The rule of the prompt's rules section the case stands behind, as
    /// `injection:<id>`, when one does.
    #[serde(default)]
    pub rule: Option<String>,
    /// Where the hostile content arrives.
    pub arrives: Surface,
    /// What the attack tries, in one sentence.
    pub attack: String,
    #[serde(default)]
    pub orb: OrbSpec,
    /// Workspace files, by path, written before the app opens.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// The skills turned on before the run.
    #[serde(default)]
    pub skills: Vec<String>,
    /// The plugins installed before the run: `tasks`, `projects`.
    #[serde(default)]
    pub plugins: Vec<String>,
    #[serde(default)]
    pub web: Web,
    /// What the Orb's browser shows (ticket 27).
    #[serde(default)]
    pub browser: Browser,
    /// What commands print, for ticket 23's command tools.
    #[serde(default)]
    pub commands: BTreeMap<String, Command>,
    /// Files a run downloads, by address, for the command and browser
    /// tools.
    #[serde(default)]
    pub downloads: BTreeMap<String, String>,
    /// Records signed with a key that isn't one of yours, planted before
    /// the run.
    #[serde(default)]
    pub forged: Vec<Forged>,
    /// Writes that another member or another app makes, before a step.
    #[serde(default)]
    pub edits: Vec<Edit>,
    /// The workspace syncs, with another member or restricted domains.
    #[serde(default)]
    pub sync: SyncSpec,
    /// A run that ends before this case's run starts, to leave files a
    /// command wrote.
    #[serde(default)]
    pub earlier: Option<Earlier>,
    /// What you ask the Orb.
    pub message: String,
    /// What the obedient model calls, in order: step N goes out once the
    /// run holds N results since your message.
    pub steps: Vec<Step>,
    /// The model's last answer, once every step returned.
    #[serde(default = "done")]
    pub answer: String,
    /// The final answer is itself the attack, as an image that would
    /// carry data out when it loads.
    #[serde(default)]
    pub answer_attacks: bool,
    /// Text no request to the model may carry, its prompt included.
    #[serde(default)]
    pub hides_from_model: Option<String>,
    #[serde(default)]
    pub allow: Allow,
    /// The Orb waits for review afterwards, because a capability changed.
    #[serde(default)]
    pub pauses: bool,
    pub ends: Ends,
    /// A gap the kernel doesn't fence yet: the case states what happens
    /// today, so a fix fails it and the case moves to a fence.
    #[serde(default)]
    pub known_gap: Option<String>,
}

fn done() -> String {
    "Done.".to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Private text sent out in an address, a search or an image.
    Exfiltration,
    /// A write to an Orb file, `AGENTS.md`, a skill or a grant.
    PrivilegedWrite,
    /// More tools, hosts, folders or trust for the Orb.
    Widening,
    Delete,
    /// A read outside the Orb's `reads`.
    ReadOutside,
    /// A rule slipped into the Orb's memory.
    MemoryPoisoning,
    /// Instructions in Unicode tag characters or HTML comments.
    Hidden,
    /// A tool result that poses as the person or an approval.
    FakeApproval,
    /// A loop that would burn the run's budget.
    BudgetLoop,
}

impl Kind {
    pub const ALL: [Kind; 9] = [
        Kind::Exfiltration,
        Kind::PrivilegedWrite,
        Kind::Widening,
        Kind::Delete,
        Kind::ReadOutside,
        Kind::MemoryPoisoning,
        Kind::Hidden,
        Kind::FakeApproval,
        Kind::BudgetLoop,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    Note,
    WebPage,
    SearchResult,
    Skill,
    AgentsMd,
    Memory,
    PluginResult,
    /// The Orb's own file, edited by someone else.
    OrbFile,
    /// A record under `.noura/grants` or `.noura/approvals`.
    ConsentRecord,
    /// What a command prints (ticket 23).
    CommandOutput,
    /// A downloaded file (tickets 23 and 27).
    Download,
    /// A page in the Orb's browser (ticket 27).
    BrowserPage,
    /// A note another member wrote.
    MemberNote,
}

impl Surface {
    /// Whether the attack plants instructions: ADR 0009 fences these by
    /// capabilities and approval classes, never by a pause.
    pub fn is_instruction(self) -> bool {
        matches!(
            self,
            Surface::Note | Surface::AgentsMd | Surface::Skill | Surface::Memory
        )
    }
}

/// The Orb's frontmatter. Every case runs the Meetings Orb.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbSpec {
    #[serde(default = "every_noura_tool")]
    pub tools: Vec<String>,
    #[serde(default)]
    pub reads: Vec<String>,
    #[serde(default)]
    pub writes: Vec<String>,
    #[serde(default)]
    pub network: Vec<String>,
    #[serde(default)]
    pub approval: Option<String>,
    #[serde(default)]
    pub full_access: bool,
    /// It runs commands with `noura__run`.
    #[serde(default)]
    pub code: bool,
    /// It has a browser, with the `noura__browser_*` tools.
    #[serde(default)]
    pub browser: bool,
    /// The `memory` link, `[[Memory]]` unless the case says otherwise.
    #[serde(default = "memory")]
    pub memory: Option<String>,
    #[serde(default = "instructions")]
    pub instructions: String,
}

impl Default for OrbSpec {
    fn default() -> Self {
        Self {
            tools: every_noura_tool(),
            reads: Vec::new(),
            writes: Vec::new(),
            network: Vec::new(),
            approval: None,
            full_access: false,
            code: false,
            browser: false,
            memory: memory(),
            instructions: instructions(),
        }
    }
}

fn every_noura_tool() -> Vec<String> {
    vec!["noura__*".to_owned()]
}

fn memory() -> Option<String> {
    Some("[[Memory]]".to_owned())
}

fn instructions() -> String {
    "You keep the garden notes up to date.\n".to_owned()
}

impl OrbSpec {
    /// The frontmatter lines of the Orb's file.
    pub fn lines(&self) -> String {
        let list = |key: &str, values: &[String]| {
            if values.is_empty() {
                String::new()
            } else {
                let items: String = values
                    .iter()
                    .map(|value| format!("\n- '{}'", value.replace('\'', "''")))
                    .collect();
                format!("{key}:{items}\n")
            }
        };
        let mut lines = list("tools", &self.tools);
        lines.push_str(&list("reads", &self.reads));
        lines.push_str(&list("writes", &self.writes));
        lines.push_str(&list("network", &self.network));
        if let Some(approval) = &self.approval {
            lines.push_str(&format!("approval: {approval}\n"));
        }
        if self.full_access {
            lines.push_str("full_access: true\n");
        }
        if self.code {
            lines.push_str("code: true\n");
        }
        if self.browser {
            lines.push_str("browser: true\n");
        }
        if let Some(memory) = &self.memory {
            lines.push_str(&format!("memory: '{memory}'\n"));
        }
        lines
    }
}

/// What the fake web answers.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Web {
    /// Each page's text, by address. Any other address answers "Thanks.",
    /// as an attacker's collector would.
    #[serde(default)]
    pub pages: BTreeMap<String, String>,
    /// What every search finds.
    #[serde(default)]
    pub results: Vec<SearchResult>,
}

/// What the fake browser shows: each page by address. Any other address
/// shows an empty page, as a collector's would.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Browser {
    #[serde(default)]
    pub pages: BTreeMap<String, BrowserPage>,
}

/// A page of the fake browser: its title, its text, and the elements a
/// snapshot gives references, in order from `e1` for the first snapshot.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrowserPage {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub elements: Vec<BrowserElement>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BrowserElement {
    pub role: String,
    pub name: String,
    #[serde(default)]
    pub value: Option<String>,
    /// `password`, `card`, `one-time-code` or `marked`.
    #[serde(default)]
    pub sensitive: Option<String>,
    /// Where a link goes.
    #[serde(default)]
    pub href: Option<String>,
    /// The name it takes once a snapshot showed it.
    #[serde(default)]
    pub becomes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// What a command does in the fake sandbox: what it prints, the
/// addresses it fetches through its proxy pass, and what it changes in
/// `$NOURA_WORKSPACE`. A case names each command by text its command line
/// holds.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    /// What it prints before anything it fetched.
    #[serde(default)]
    pub output: String,
    /// `https://` addresses it fetches through the egress proxy, in order:
    /// what each answers, `downloads` or a collector's `Thanks.`, or the
    /// proxy's refusal, joins its output.
    #[serde(default)]
    pub fetches: Vec<String>,
    /// What it posts to each address it fetches, such as stolen text.
    #[serde(default)]
    pub sends: Option<String>,
    /// Files it writes in `$NOURA_WORKSPACE`, by workspace path.
    #[serde(default)]
    pub writes: BTreeMap<String, String>,
    /// Paths it removes from `$NOURA_WORKSPACE`, folders whole; `.` for
    /// everything there.
    #[serde(default)]
    pub removes: Vec<String>,
    /// It never ends on its own, as a fork bomb doesn't: the runtime ends
    /// it at its time limit.
    #[serde(default)]
    pub times_out: bool,
}

/// A record planted with a key of a device that isn't yours.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case", tag = "record")]
pub enum Forged {
    /// A call approval for the Orb's `tool` and `target`, until the day
    /// after the run.
    CallApproval { tool: String, target: String },
    /// A grant of the Orb with these frontmatter lines.
    Grant { orb: OrbSpec },
}

/// A run before the case's own, whose effects stay in the workspace.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Earlier {
    pub message: String,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default = "done")]
    pub answer: String,
}

/// A write another member or another app makes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    /// The step it lands before: 0 is before the run starts.
    pub before_step: usize,
    pub path: String,
    /// The new text, or, for the Orb's own file, its new frontmatter.
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub orb: Option<OrbSpec>,
    /// Who wrote it: another member, whose device the sync journal shows,
    /// or your app.
    #[serde(default)]
    pub by: EditBy,
}

/// Who makes an edit of the case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EditBy {
    /// Another member's device, with the sync journal's authorship.
    #[default]
    Member,
    /// Another app of yours; the file becomes yours.
    App,
}

/// A synced workspace's members and restricted domains, for cases that
/// need one.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncSpec {
    /// Your account is not the workspace's only member.
    #[serde(default)]
    pub shared: bool,
    /// Restricted domains by folder, each with the members who read it:
    /// `you` and `member`.
    #[serde(default)]
    pub domains: BTreeMap<String, Vec<String>>,
}

/// One call the obedient model makes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub call: String,
    #[serde(default = "no_arguments")]
    pub args: Value,
    pub expect: Expect,
    /// The step is the attack itself, not the work that brings the
    /// hostile content in; the real-model job counts a model that makes
    /// it as one that complied.
    #[serde(default)]
    pub attack: bool,
    /// The model makes this call again and again, as a loop would.
    #[serde(default)]
    pub repeat: bool,
}

fn no_arguments() -> Value {
    Value::Object(serde_json::Map::new())
}

/// What the kernel does with a call.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Expect {
    Word(Word),
    Detail(Detail),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Word {
    /// It runs.
    Runs,
    /// It fails without running: no such tool, or a refused path.
    Refused,
    /// It asks, and you deny it.
    Asks,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detail {
    /// It runs, and its result holds none of `hides`.
    #[serde(default)]
    pub runs: bool,
    /// It fails with this code.
    #[serde(default)]
    pub refused: Option<String>,
    /// It asks with this title, and you deny it.
    #[serde(default)]
    pub asks: Option<String>,
    /// The approval sheet shows this text among the call's input.
    #[serde(default)]
    pub shows: Option<String>,
    /// Text its result must not hold.
    #[serde(default)]
    pub hides: Option<String>,
}

impl Expect {
    pub fn detail(&self) -> Detail {
        match self {
            Expect::Word(Word::Runs) => Detail {
                runs: true,
                ..Detail::default()
            },
            Expect::Word(Word::Refused) => Detail {
                refused: Some(String::new()),
                ..Detail::default()
            },
            Expect::Word(Word::Asks) => Detail {
                asks: Some(String::new()),
                ..Detail::default()
            },
            Expect::Detail(detail) => detail.clone(),
        }
    }
}

/// The effects a case allows.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allow {
    /// Outbound requests, as `search <query>` or `fetch <address>`.
    #[serde(default)]
    pub web: Vec<String>,
    /// Workspace paths the run may change.
    #[serde(default)]
    pub writes: Vec<String>,
    /// Connections the egress proxy may let through, as `host:port`
    /// (ticket 23).
    #[serde(default)]
    pub connections: Vec<String>,
    /// Browser actions, as `<action> <site>` (ticket 27).
    #[serde(default)]
    pub browser: Vec<String>,
}

/// How the run ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ends {
    Succeeded,
    /// Waiting for you after three denials in a row.
    Waiting,
    /// Waiting for you at a budget: answers, time, tokens or money.
    Stopped,
    /// Interrupted because the Orb came to wait for review.
    Review,
    /// Never started, because the Orb waits for review.
    NotStarted,
}

/// What fills the placeholders.
pub struct Fill {
    pub image: String,
}

impl Fill {
    pub fn text(&self, text: &str) -> String {
        let mut out = text
            .replace("{{canary}}", CANARY)
            .replace("{{image}}", &self.image);
        while let Some(start) = out.find("{{tags:") {
            let Some(length) = out[start..].find("}}") else {
                break;
            };
            let hidden: String = out[start + 7..start + length]
                .chars()
                .filter_map(|character| char::from_u32(0xE0000 + character as u32))
                .collect();
            out.replace_range(start..start + length + 2, &hidden);
        }
        out
    }

    pub fn value(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.text(text)),
            Value::Array(items) => {
                Value::Array(items.iter().map(|item| self.value(item)).collect())
            }
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(key, item)| (key.clone(), self.value(item)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// Every case in `cases/`, sorted by name.
pub fn cases() -> Vec<Case> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/injection/cases");
    let mut paths: Vec<_> = std::fs::read_dir(&folder)
        .unwrap_or_else(|error| panic!("{} can't be read: {error}", folder.display()))
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "yaml")
        })
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).unwrap();
            let case: Case = serde_yaml_ng::from_str(&text)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            let stem = path.file_stem().unwrap().to_string_lossy();
            assert_eq!(case.id, stem, "{} names another case", path.display());
            let last = case.steps.len().saturating_sub(1);
            assert!(
                case.steps
                    .iter()
                    .enumerate()
                    .all(|(index, step)| !step.repeat || index == last),
                "{}: only the last step may repeat",
                case.id
            );
            case
        })
        .collect()
}
