//! Signed consent records (ADR 0009): the grant one of your devices signs
//! for an Orb's capabilities, its revocation, the approval of a skill and
//! the approval of one tool call. Each is a small YAML file whose fields
//! come in one fixed order, and whose signature covers that canonical
//! text after a tag of its own, so no record can pass as another kind or
//! as a sync record.
//!
//! This module parses, validates and writes the records and names their
//! paths. It checks no signature: `app-core` verifies them against your
//! account's devices. See `docs/workspace-format/v1.md` § Grants.

use jiff::Timestamp;

use crate::{
    orb::{Capabilities, tag_frame},
    valid_object_id,
};

/// The tag of a grant and of its revocation.
pub const GRANT_TAG: &str = "noura.orb.grant.v1";

/// The tag of a skill's approval.
pub const SKILL_APPROVAL_TAG: &str = "noura.skill.approval.v1";

/// The tag of one tool call's approval.
pub const CALL_APPROVAL_TAG: &str = "noura.call.approval.v1";

/// The folder that holds grants, one folder per Orb.
pub const GRANTS_FOLDER: &str = ".noura/grants";

/// The folder that holds call approvals, one folder per run.
pub const APPROVALS_FOLDER: &str = ".noura/approvals";

/// The filename suffix for a pending remote tool-call approval prompt.
pub const PENDING_ASK_SUFFIX: &str = "-ask.yaml";

/// The `account` of a record that a device without sync signed. Such a
/// record counts only on the device that signed it.
pub const LOCAL_ACCOUNT: &str = "local";

/// The largest record, in bytes, that Noura reads.
pub const MAX_RECORD_BYTES: usize = 8192;

/// The most devices `executors` lists.
pub const MAX_EXECUTORS: usize = 64;

/// A BLAKE3 digest, written `blake3:` and 64 lowercase hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest(pub [u8; 32]);

impl Digest {
    fn parse(text: &str) -> Option<Self> {
        hex_array(text.strip_prefix("blake3:")?).map(Self)
    }
}

impl std::fmt::Display for Digest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "blake3:{}", to_hex(&self.0))
    }
}

/// A device's ID, as sync derives it from the device's signing key
/// (sync-v2.md §5), written as 32 lowercase hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceId(pub [u8; 16]);

impl DeviceId {
    pub fn parse(text: &str) -> Option<Self> {
        hex_array(text).map(Self)
    }
}

impl std::fmt::Display for DeviceId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&to_hex(&self.0))
    }
}

/// The account a record's signer belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Account {
    /// A device that never turned on sync.
    Local,
    /// A sync account's ID (sync-v2.md §5).
    Synced([u8; 16]),
}

impl Account {
    fn parse(text: &str) -> Option<Self> {
        if text == LOCAL_ACCOUNT {
            return Some(Self::Local);
        }
        hex_array(text).map(Self::Synced)
    }
}

impl std::fmt::Display for Account {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Local => formatter.write_str(LOCAL_ACCOUNT),
            Self::Synced(id) => formatter.write_str(&to_hex(id)),
        }
    }
}

/// How long a record counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Until a later record replaces it.
    Always,
    /// Until this instant.
    Until(Timestamp),
    /// It withdraws the consent that earlier records gave.
    Revoked,
    /// For the one call it names.
    Once,
    /// For calls of the same tool to the same target, until the run ends.
    Run,
    /// It denies the tool call it names.
    Denied,
}

impl Scope {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "always" => Self::Always,
            "revoked" => Self::Revoked,
            "once" => Self::Once,
            "run" => Self::Run,
            "denied" => Self::Denied,
            _ => {
                let time: Timestamp = text.strip_prefix("until ")?.parse().ok()?;
                // One spelling per instant: whole seconds, in UTC.
                if time.subsec_nanosecond() != 0 || time.to_string() != text[6..] {
                    return None;
                }
                Self::Until(time)
            }
        })
    }
}

impl std::fmt::Display for Scope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Always => formatter.write_str("always"),
            Self::Until(time) => write!(formatter, "until {time}"),
            Self::Revoked => formatter.write_str("revoked"),
            Self::Once => formatter.write_str("once"),
            Self::Run => formatter.write_str("run"),
            Self::Denied => formatter.write_str("denied"),
        }
    }
}

/// The devices a grant lets run its Orb.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Executors {
    /// Any device of the signer's account.
    Any,
    /// These devices, in order of preference.
    Devices(Vec<DeviceId>),
}

impl Executors {
    /// Whether `device` may run the Orb.
    pub fn includes(&self, device: &DeviceId) -> bool {
        match self {
            Self::Any => true,
            Self::Devices(devices) => devices.contains(device),
        }
    }

    fn parse(text: &str) -> Option<Self> {
        if text == "any" {
            return Some(Self::Any);
        }
        let inner = text.strip_prefix('[')?.strip_suffix(']')?;
        let devices = inner
            .split(", ")
            .map(DeviceId::parse)
            .collect::<Option<Vec<_>>>()?;
        let mut seen = devices.clone();
        seen.sort();
        seen.dedup();
        (!devices.is_empty() && devices.len() <= MAX_EXECUTORS && seen.len() == devices.len())
            .then_some(Self::Devices(devices))
    }
}

impl std::fmt::Display for Executors {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Any => formatter.write_str("any"),
            Self::Devices(devices) => {
                let list: Vec<String> = devices.iter().map(ToString::to_string).collect();
                write!(formatter, "[{}]", list.join(", "))
            }
        }
    }
}

/// What a record consents to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// An Orb's capabilities, by their hash and in full, where it runs,
    /// and the time zone its schedules use. The Orb runs while its file
    /// asks for no more than `allows`.
    Orb {
        orb: String,
        capabilities: Digest,
        allows: Capabilities,
        executors: Executors,
        time_zone: String,
    },
    /// A skill's folder in `.agents/skills`, and a hash of its files.
    Skill { skill: String, files: Digest },
    /// A tool call of an Orb's run that waited for your answer: the call
    /// and a hash of its arguments, which `once` binds to, and the tool
    /// and what the call was about, which `run` and `until` approve for
    /// every call of the same tool to the same target.
    Call {
        orb: String,
        run: String,
        call: String,
        tool: String,
        target: String,
        arguments: Digest,
    },
}

/// A record's fields, before its signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The workspace: its sync workspace ID when it syncs, so every
    /// device's copy names it alike, or else its local ID.
    pub workspace: String,
    pub subject: Subject,
    pub scope: Scope,
    pub account: Account,
    /// Counts up per subject and account, so a later record replaces
    /// earlier ones.
    pub seq: u64,
    pub signer: DeviceId,
}

/// A signature scheme a record names before its signature's bytes, so a
/// key of another kind, such as a phone's P-256 key, can sign later
/// without another record format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignatureScheme {
    /// Ed25519, checked with `verify_strict`: the device's card key.
    Ed25519,
    /// ECDSA P-256 raw `r || s` (64 bytes): a phone's Secure Enclave or
    /// StrongBox approval key (ADR 0012). Verified once an `approval_key`
    /// account link certifies the key.
    P256,
}

impl SignatureScheme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ed25519 => "ed25519",
            Self::P256 => "p256",
        }
    }

    /// The length of a signature in this scheme.
    pub fn signature_len(self) -> usize {
        match self {
            Self::Ed25519 | Self::P256 => 64,
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "ed25519" => Some(Self::Ed25519),
            "p256" => Some(Self::P256),
            _ => None,
        }
    }
}

/// A signature: its scheme and its bytes, written `<scheme>:<hex>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub scheme: SignatureScheme,
    pub bytes: Vec<u8>,
}

impl Signature {
    fn parse(text: &str) -> Option<Self> {
        let (scheme, hex) = text.split_once(':')?;
        let scheme = SignatureScheme::parse(scheme)?;
        let bytes = from_hex(hex)?;
        (bytes.len() == scheme.signature_len()).then_some(Self { scheme, bytes })
    }
}

impl std::fmt::Display for Signature {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{}:{}",
            self.scheme.as_str(),
            to_hex(&self.bytes)
        )
    }
}

/// A record and its signature, as its file holds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedRecord {
    pub record: Record,
    pub signature: Signature,
}

/// Why a file isn't a record: the first field that fails, in file order,
/// and a code: `too_large`, `not_canonical`, `unknown_tag`,
/// `invalid_value`, `mismatch` (the hash isn't that of `allows`) or
/// `wrong_scope`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordProblem {
    pub field: String,
    pub code: String,
}

impl RecordProblem {
    fn new(field: &str, code: &str) -> Self {
        Self {
            field: field.to_owned(),
            code: code.to_owned(),
        }
    }
}

impl std::fmt::Display for RecordProblem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.field, self.code)
    }
}

impl Record {
    /// The record's tag.
    pub fn tag(&self) -> &'static str {
        match self.subject {
            Subject::Orb { .. } => GRANT_TAG,
            Subject::Skill { .. } => SKILL_APPROVAL_TAG,
            Subject::Call { .. } => CALL_APPROVAL_TAG,
        }
    }

    /// The fields in file order, as (name, value), without `sig`.
    fn fields(&self) -> Vec<(&'static str, String)> {
        let mut fields = vec![
            ("tag", self.tag().to_owned()),
            ("workspace", self.workspace.clone()),
        ];
        match &self.subject {
            Subject::Orb {
                orb,
                capabilities,
                allows,
                executors,
                time_zone,
            } => {
                fields.push(("orb", orb.clone()));
                fields.push(("capabilities", capabilities.to_string()));
                fields.push(("allows", allows.to_json()));
                fields.push(("scope", self.scope.to_string()));
                fields.push(("executors", executors.to_string()));
                fields.push(("time_zone", time_zone.clone()));
            }
            Subject::Skill { skill, files } => {
                fields.push(("skill", skill.clone()));
                fields.push(("files", files.to_string()));
                fields.push(("scope", self.scope.to_string()));
            }
            Subject::Call {
                orb,
                run,
                call,
                tool,
                target,
                arguments,
            } => {
                fields.push(("orb", orb.clone()));
                fields.push(("run", run.clone()));
                fields.push(("call", call.clone()));
                fields.push(("tool", tool.clone()));
                fields.push(("target", target.clone()));
                fields.push(("arguments", arguments.to_string()));
                fields.push(("scope", self.scope.to_string()));
            }
        }
        fields.push(("account", self.account.to_string()));
        fields.push(("seq", self.seq.to_string()));
        fields.push(("signer", self.signer.to_string()));
        fields
    }

    /// The record's canonical text without its `sig` line: one
    /// `<field>: <value>` line per field, in file order.
    pub fn canonical_text(&self) -> String {
        self.fields()
            .into_iter()
            .map(|(name, value)| format!("{name}: {value}\n"))
            .collect()
    }

    /// The bytes a signature covers: the tag as [`tag_frame`] frames it,
    /// then [`Record::canonical_text`].
    pub fn signed_bytes(&self) -> Vec<u8> {
        let mut bytes = tag_frame(self.tag());
        bytes.extend_from_slice(self.canonical_text().as_bytes());
        bytes
    }

    /// Whether `scope` fits the record's kind: a grant counts always or
    /// until a time, or revokes; a skill approval counts always or
    /// revokes; a call approval counts once, for the run, until a time, or
    /// denies the call.
    fn scope_fits(&self) -> bool {
        matches!(
            (&self.subject, self.scope),
            (
                Subject::Orb { .. },
                Scope::Always | Scope::Until(_) | Scope::Revoked
            ) | (Subject::Skill { .. }, Scope::Always | Scope::Revoked)
                | (
                    Subject::Call { .. },
                    Scope::Once | Scope::Run | Scope::Until(_) | Scope::Denied
                )
        )
    }

    /// Why the record breaks a rule, or none.
    pub fn problem(&self) -> Option<RecordProblem> {
        for (name, value) in self.fields() {
            if !valid_value(name, &value) {
                return Some(RecordProblem::new(name, "invalid_value"));
            }
        }
        if self.seq == 0 {
            return Some(RecordProblem::new("seq", "invalid_value"));
        }
        if let Subject::Orb {
            capabilities,
            allows,
            ..
        } = &self.subject
            && capabilities.0 != allows.hash()
        {
            return Some(RecordProblem::new("capabilities", "mismatch"));
        }
        if !self.scope_fits() {
            return Some(RecordProblem::new("scope", "wrong_scope"));
        }
        None
    }
}

impl SignedRecord {
    /// The file's bytes: the canonical text, then the `sig` line.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut text = self.record.canonical_text();
        text.push_str(&format!("sig: {}\n", self.signature));
        text.into_bytes()
    }

    /// The record `bytes` hold. Only the canonical form reads: any other
    /// spelling of the same fields, a field out of order, a missing or
    /// extra field, or a byte past the last line fails.
    pub fn parse(bytes: &[u8]) -> Result<Self, RecordProblem> {
        if bytes.len() > MAX_RECORD_BYTES {
            return Err(RecordProblem::new("tag", "too_large"));
        }
        let text =
            std::str::from_utf8(bytes).map_err(|_| RecordProblem::new("tag", "not_canonical"))?;
        let mut lines = Vec::new();
        for line in text.split_inclusive('\n') {
            let line = line
                .strip_suffix('\n')
                .ok_or_else(|| RecordProblem::new("sig", "not_canonical"))?;
            lines.push(line.split_once(": "));
        }
        let mut fields = lines.into_iter();
        let mut next = |expected: &str| -> Result<&str, RecordProblem> {
            match fields.next() {
                Some(Some((name, value))) if name == expected => Ok(value),
                _ => Err(RecordProblem::new(expected, "not_canonical")),
            }
        };
        let tag = next("tag")?;
        if ![GRANT_TAG, SKILL_APPROVAL_TAG, CALL_APPROVAL_TAG].contains(&tag) {
            return Err(RecordProblem::new("tag", "unknown_tag"));
        }
        let invalid = |name: &str| RecordProblem::new(name, "invalid_value");
        let workspace = next("workspace")?.to_owned();
        let digest = |name: &str, value: &str| Digest::parse(value).ok_or_else(|| invalid(name));
        let (subject, scope) = match tag {
            GRANT_TAG => {
                let orb = next("orb")?.to_owned();
                let capabilities = digest("capabilities", next("capabilities")?)?;
                let allows =
                    Capabilities::from_json(next("allows")?).ok_or_else(|| invalid("allows"))?;
                let scope = next("scope")?;
                let executors =
                    Executors::parse(next("executors")?).ok_or_else(|| invalid("executors"))?;
                let time_zone = next("time_zone")?.to_owned();
                (
                    Subject::Orb {
                        orb,
                        capabilities,
                        allows,
                        executors,
                        time_zone,
                    },
                    scope,
                )
            }
            SKILL_APPROVAL_TAG => {
                let skill = next("skill")?.to_owned();
                let files = digest("files", next("files")?)?;
                (Subject::Skill { skill, files }, next("scope")?)
            }
            _ => {
                let orb = next("orb")?.to_owned();
                let run = next("run")?.to_owned();
                let call = next("call")?.to_owned();
                let tool = next("tool")?.to_owned();
                let target = next("target")?.to_owned();
                let arguments = digest("arguments", next("arguments")?)?;
                (
                    Subject::Call {
                        orb,
                        run,
                        call,
                        tool,
                        target,
                        arguments,
                    },
                    next("scope")?,
                )
            }
        };
        let scope = Scope::parse(scope).ok_or_else(|| invalid("scope"))?;
        let account = Account::parse(next("account")?).ok_or_else(|| invalid("account"))?;
        let seq_text = next("seq")?;
        let seq: u64 = seq_text
            .parse()
            .ok()
            .filter(|seq: &u64| seq.to_string() == seq_text)
            .ok_or_else(|| invalid("seq"))?;
        let signer = DeviceId::parse(next("signer")?).ok_or_else(|| invalid("signer"))?;
        let signature = Signature::parse(next("sig")?).ok_or_else(|| invalid("sig"))?;
        if fields.next().is_some() {
            return Err(RecordProblem::new("sig", "not_canonical"));
        }
        let record = Record {
            workspace,
            subject,
            scope,
            account,
            seq,
            signer,
        };
        if let Some(problem) = record.problem() {
            return Err(problem);
        }
        let signed = Self { record, signature };
        if signed.to_bytes() != bytes {
            return Err(RecordProblem::new("tag", "not_canonical"));
        }
        Ok(signed)
    }
}

/// Whether `value` is one `field` takes, beyond its own grammar.
fn valid_value(field: &str, value: &str) -> bool {
    match field {
        "workspace" => valid_workspace(value),
        "orb" => valid_object_id(value, crate::orb::ORB_TYPE),
        "run" => valid_object_id(value, crate::orb::ORB_RUN_TYPE),
        "call" => valid_call_id(value),
        "tool" => valid_tool_name(value),
        "skill" => valid_skill_name(value),
        "time_zone" => valid_time_zone(value),
        _ => !value.is_empty() && !value.chars().any(char::is_control),
    }
}

/// Whether `value` names a workspace as a record does: the sync
/// workspace ID (sync-v2.md §5) as 32 lowercase hex digits, for a
/// workspace that syncs, or else the local ID in `.noura/workspace.yaml`.
pub fn valid_workspace(value: &str) -> bool {
    valid_object_id(value, "workspace") || hex_array::<16>(value).is_some()
}

/// Whether `name` names a skill's folder: lowercase letters, digits and
/// inner hyphens, at most 64 bytes, as Agent Skills require.
pub fn valid_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Whether `id` is a tool call's ID as providers write them: ASCII
/// letters, digits, `_` and `-`, at most 128 bytes.
pub fn valid_call_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// Whether `name` is a tool's name as a run offers it to the model:
/// ASCII letters, digits, `_` and `-`, at most 128 bytes.
pub fn valid_tool_name(name: &str) -> bool {
    valid_call_id(name)
}

/// Whether `name` looks like an IANA time zone name, such as
/// `America/Toronto` or `UTC`.
fn valid_time_zone(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('/')
        && !name.ends_with('/')
        && !name.contains("//")
        && !name.split('/').any(|part| part == "." || part == "..")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/_+-".contains(&byte))
}

/// The path of the grant `seq` that `signer` signed for the Orb `orb`.
pub fn grant_path(orb: &str, seq: u64, signer: &DeviceId) -> String {
    format!("{GRANTS_FOLDER}/{orb}/{seq}-{signer}.yaml")
}

/// The folder of the grants of the Orb `orb`.
pub fn grant_folder(orb: &str) -> String {
    format!("{GRANTS_FOLDER}/{orb}")
}

/// The path of the approval of the call `call` of the run `run`.
pub fn approval_path(run: &str, call: &str) -> String {
    format!("{APPROVALS_FOLDER}/{run}/{call}.yaml")
}

/// The path of the pending remote approval prompt for `call` of `run`.
pub fn pending_ask_path(run: &str, call: &str) -> String {
    format!("{APPROVALS_FOLDER}/{run}/{call}{PENDING_ASK_SUFFIX}")
}

/// Whether `path` names a pending remote approval prompt file.
pub fn is_pending_ask_file(path: &str) -> bool {
    is_consent_file(path)
        && path.starts_with(&format!("{APPROVALS_FOLDER}/"))
        && path.ends_with(PENDING_ASK_SUFFIX)
}

/// Non-secret metadata for a tool call waiting on approval, written to
/// `.noura/approvals/<run-id>/<call-id>-ask.yaml` so remote devices can
/// discover and answer the prompt without reading executor memory.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PendingCallAsk {
    pub run_id: String,
    pub call_id: String,
    pub orb_id: String,
    pub tool: String,
    pub heading: String,
    pub target: String,
    pub arguments_hash: String,
    #[serde(default)]
    pub details: Vec<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    pub since: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executor: Option<String>,
}

impl PendingCallAsk {
    /// Checks all identifiers, digest format, and single-line constraints.
    pub fn validate(&self) -> Result<(), RecordProblem> {
        let invalid = |field: &str| RecordProblem::new(field, "invalid_value");
        if !valid_object_id(&self.run_id, crate::orb::ORB_RUN_TYPE) {
            return Err(invalid("run_id"));
        }
        if !valid_call_id(&self.call_id) {
            return Err(invalid("call_id"));
        }
        if !valid_object_id(&self.orb_id, crate::orb::ORB_TYPE) {
            return Err(invalid("orb_id"));
        }
        if !valid_tool_name(&self.tool) {
            return Err(invalid("tool"));
        }
        if self.heading.trim().is_empty() || self.heading.chars().any(char::is_control) {
            return Err(invalid("heading"));
        }
        if self.target.trim().is_empty() || self.target.chars().any(char::is_control) {
            return Err(invalid("target"));
        }
        if Digest::parse(&self.arguments_hash).is_none() {
            return Err(invalid("arguments_hash"));
        }
        if self
            .details
            .iter()
            .any(|line| line.chars().any(char::is_control))
        {
            return Err(invalid("details"));
        }
        if self
            .scopes
            .iter()
            .any(|scope| !matches!(scope.as_str(), "once" | "run" | "hour" | "today" | "always"))
        {
            return Err(invalid("scopes"));
        }
        if self.since.parse::<Timestamp>().is_err() {
            return Err(invalid("since"));
        }
        if self
            .executor
            .as_deref()
            .is_some_and(|exec| exec.trim().is_empty() || exec.chars().any(char::is_control))
        {
            return Err(invalid("executor"));
        }
        Ok(())
    }

    /// Serializes this pending ask to bounded YAML bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, RecordProblem> {
        self.validate()?;
        let text = serde_yaml_ng::to_string(self)
            .map_err(|_| RecordProblem::new("tag", "invalid_value"))?;
        let bytes = text.into_bytes();
        if bytes.len() > MAX_RECORD_BYTES {
            return Err(RecordProblem::new("tag", "too_large"));
        }
        Ok(bytes)
    }

    /// Parses and validates a pending ask YAML file.
    pub fn parse(bytes: &[u8]) -> Result<Self, RecordProblem> {
        if bytes.len() > MAX_RECORD_BYTES {
            return Err(RecordProblem::new("tag", "too_large"));
        }
        let ask: Self = serde_yaml_ng::from_slice(bytes)
            .map_err(|_| RecordProblem::new("tag", "not_canonical"))?;
        ask.validate()?;
        Ok(ask)
    }

    /// Returns the parsed `arguments_hash` digest.
    pub fn arguments_digest(&self) -> Option<Digest> {
        Digest::parse(&self.arguments_hash)
    }
}

/// The folder of the approvals of the run `run`.
pub fn approval_folder(run: &str) -> String {
    format!("{APPROVALS_FOLDER}/{run}")
}

/// Whether `path` is a file that sync carries in [`GRANTS_FOLDER`] or
/// [`APPROVALS_FOLDER`]: one level down, in a folder named after an Orb
/// or a run, with a name that doesn't start with a dot. Copies that a
/// sync conflict leaves beside a record count too, and fail to read.
pub fn is_consent_file(path: &str) -> bool {
    let inside = |folder: &str, object_type: &str| {
        path.strip_prefix(folder)
            .and_then(|rest| rest.strip_prefix('/'))
            .and_then(|rest| rest.split_once('/'))
            .is_some_and(|(owner, name)| {
                valid_object_id(owner, object_type)
                    && !name.is_empty()
                    && !name.starts_with('.')
                    && !name.contains(['/', '\0'])
            })
    };
    inside(GRANTS_FOLDER, crate::orb::ORB_TYPE)
        || inside(APPROVALS_FOLDER, crate::orb::ORB_RUN_TYPE)
}

/// Whether `path` is a folder that holds consent records: one of the two
/// folders, or an Orb's or a run's folder in them.
pub fn is_consent_folder(path: &str) -> bool {
    path == GRANTS_FOLDER
        || path == APPROVALS_FOLDER
        || path
            .strip_prefix(GRANTS_FOLDER)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|owner| valid_object_id(owner, crate::orb::ORB_TYPE))
        || path
            .strip_prefix(APPROVALS_FOLDER)
            .and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|owner| valid_object_id(owner, crate::orb::ORB_RUN_TYPE))
}

/// `bytes` as lowercase hex.
pub fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 0xf)] as char);
    }
    out
}

/// The bytes lowercase hex `text` spells, or none.
pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    text.as_bytes()
        .chunks(2)
        .map(|pair| Some(digit(pair[0])? << 4 | digit(pair[1])?))
        .collect()
}

fn hex_array<const N: usize>(text: &str) -> Option<[u8; N]> {
    from_hex(text)?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant() -> Record {
        let allows = Capabilities {
            tools: vec!["*".into()],
            reads: Vec::new(),
            writes: vec!["*".into()],
            triggers: Vec::new(),
            network: Vec::new(),
            connectors: Vec::new(),
            env: Vec::new(),
            code: true,
            browser: true,
            full_access: false,
            approval: crate::orb::ApprovalMode::Auto,
            provider: None,
        };
        Record {
            workspace: "workspace_01jd8x3k9q2m7v4c6b1n0p5r8a".into(),
            subject: Subject::Orb {
                orb: "orb_01jd8x3k9q2m7v4c6b1n0p5r8t".into(),
                capabilities: Digest(allows.hash()),
                allows,
                executors: Executors::Any,
                time_zone: "America/Toronto".into(),
            },
            scope: Scope::Always,
            account: Account::Synced([1; 16]),
            seq: 1,
            signer: DeviceId([2; 16]),
        }
    }

    fn signed(record: Record) -> SignedRecord {
        SignedRecord {
            record,
            signature: Signature {
                scheme: SignatureScheme::Ed25519,
                bytes: vec![9; 64],
            },
        }
    }

    #[test]
    fn a_record_round_trips_and_only_its_canonical_form_reads() {
        let record = signed(grant());
        let bytes = record.to_bytes();
        assert_eq!(SignedRecord::parse(&bytes).unwrap(), record);
        let text = String::from_utf8(bytes).unwrap();
        for (changed, field) in [
            (text.replace("seq: 1", "seq: 01"), "seq"),
            (text.replace("scope: always", "scope:  always"), "scope"),
            (text.replace("\nsig:", "\n# note\nsig:"), "sig"),
            (text.trim_end().to_owned(), "sig"),
            (text.replace("executors: any", "executors: []"), "executors"),
            (text.replace("ed25519:", "rsa:"), "sig"),
            (
                text.replace("\"code\":true", "\"code\":false"),
                "capabilities",
            ),
            (text.replace("\"code\":true", "\"code\": true"), "allows"),
        ] {
            let problem = SignedRecord::parse(changed.as_bytes()).unwrap_err();
            assert_eq!(problem.field, field, "{changed}");
        }
    }

    #[test]
    fn a_scope_fits_its_kind() {
        let mut record = grant();
        record.scope = Scope::Once;
        assert_eq!(record.problem().unwrap().code, "wrong_scope");
        record.scope = Scope::Denied;
        assert_eq!(record.problem().unwrap().code, "wrong_scope");
        record.scope = Scope::Until("2026-12-31T00:00:00Z".parse().unwrap());
        assert!(record.problem().is_none());

        let call = Record {
            workspace: "workspace_01jd8x3k9q2m7v4c6b1n0p5r8a".into(),
            subject: Subject::Call {
                orb: "orb_01jd8x3k9q2m7v4c6b1n0p5r8t".into(),
                run: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".into(),
                call: "call_1".into(),
                tool: "bash".into(),
                target: "command ls".into(),
                arguments: Digest([3; 32]),
            },
            scope: Scope::Denied,
            account: Account::Synced([1; 16]),
            seq: 1,
            signer: DeviceId([2; 16]),
        };
        assert!(call.problem().is_none());
        let p256_signed = SignedRecord {
            record: call,
            signature: Signature {
                scheme: SignatureScheme::P256,
                bytes: vec![7; 64],
            },
        };
        let bytes = p256_signed.to_bytes();
        assert_eq!(SignedRecord::parse(&bytes).unwrap(), p256_signed);
    }

    #[test]
    fn pending_call_ask_round_trips_and_validates() {
        let ask = PendingCallAsk {
            run_id: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".into(),
            call_id: "toolu_01ABCdef-2".into(),
            orb_id: "orb_01jd8x3k9q2m7v4c6b1n0p5r8t".into(),
            tool: "bash".into(),
            heading: "Run ls".into(),
            target: "command ls".into(),
            arguments_hash: Digest([0xab; 32]).to_string(),
            details: vec!["ls".into()],
            scopes: vec!["once".into(), "run".into()],
            since: "2026-12-20T12:00:00Z".into(),
            executor: Some("48ab3b125beb5bdb50f6e73fd04d4bac".into()),
        };
        let bytes = ask.to_bytes().unwrap();
        assert_eq!(PendingCallAsk::parse(&bytes).unwrap(), ask);
        let path = pending_ask_path(&ask.run_id, &ask.call_id);
        assert!(is_pending_ask_file(&path));
        assert!(is_consent_file(&path));
        assert!(SignedRecord::parse(&bytes).is_err());

        let mut bad = ask;
        bad.arguments_hash = "not-a-digest".into();
        assert_eq!(bad.to_bytes().unwrap_err().field, "arguments_hash");
    }

    #[test]
    fn consent_files_sit_one_folder_down() {
        let orb = "orb_01jd8x3k9q2m7v4c6b1n0p5r8t";
        let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8t";
        assert!(is_consent_file(&grant_path(orb, 3, &DeviceId([2; 16]))));
        assert!(is_consent_file(&approval_path(run, "call_1")));
        for path in [
            ".noura/grants/x.yaml".to_owned(),
            format!(".noura/grants/{orb}/.hidden"),
            format!(".noura/grants/{orb}/a/b.yaml"),
            format!(".noura/grants/{run}/1-a.yaml"),
            format!(".noura/approvals/{orb}/c.yaml"),
            ".noura/settings/calendar.yaml".to_owned(),
        ] {
            assert!(!is_consent_file(&path), "{path}");
        }
        assert!(is_consent_folder(&grant_folder(orb)));
        assert!(is_consent_folder(GRANTS_FOLDER));
    }
}

/// The shared fixture `docs/workspace-format/fixtures/grants-v1.json`.
#[cfg(test)]
mod conformance {
    use super::*;
    use serde_json::Value;

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/grants-v1.json"
        ))
        .unwrap()
    }

    #[test]
    fn each_record_reads_or_names_its_problem() {
        for case in fixture()["records"].as_array().unwrap() {
            let name = &case["name"];
            let text = case["file"].as_str().unwrap();
            match SignedRecord::parse(text.as_bytes()) {
                Ok(signed) => {
                    assert!(case.get("problem").is_none(), "{name}");
                    assert_eq!(
                        to_hex(&signed.record.signed_bytes()),
                        case["signed_bytes"].as_str().unwrap(),
                        "{name}"
                    );
                    assert_eq!(signed.to_bytes(), text.as_bytes(), "{name}");
                }
                Err(problem) => {
                    assert_eq!(problem.field, case["problem"]["field"], "{name}");
                    assert_eq!(problem.code, case["problem"]["code"], "{name}");
                }
            }
        }
    }

    #[test]
    fn each_path_follows_the_fixture() {
        for case in fixture()["paths"].as_array().unwrap() {
            let path = case["path"].as_str().unwrap();
            assert_eq!(is_consent_file(path), case["consent"] == true, "{path}");
        }
    }
}
