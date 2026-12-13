//! A run record's body: its activity log. One line per tool call the run
//! made, and one line per file a call created, edited or deleted, in the
//! order they happened. See `docs/workspace-format/v1.md` § Run records.
//!
//! ```text
//! - `tasks__create` · completed · key 534f…
//! - created `Tasks/Buy seeds.md` · id task_01jd… · to 9f86… · key 534f…
//! - edited `Notes/Plan.md` · id note_01jd… · from 1a2b… · to 3c4d… · key 77aa… · undone
//! - deleted `Notes/Old.md` · from 5e6f… · key 88bb… · kept
//! ```
//!
//! A change line names the file's path, its object's stable ID when it
//! holds one, its revision before and after the change, and the key of the
//! call that made it. Undo run marks a line `undone` once it put the file
//! back, or `kept` when the file changed after the run and stayed as it
//! was. Any other non-empty line is malformed: the record stays readable,
//! but its run can't be undone.

use std::fmt::Write as _;

use crate::{valid_object_id, valid_object_type};

/// A call that may change something, from just before it starts until it
/// returns.
pub const STARTED: &str = "started";

/// What a change did to its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// The file didn't exist before.
    Created,
    /// The file existed and has new bytes.
    Edited,
    /// The file is gone.
    Deleted,
}

impl ChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Edited => "edited",
            Self::Deleted => "deleted",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "created" => Self::Created,
            "edited" => Self::Edited,
            "deleted" => Self::Deleted,
            _ => return None,
        })
    }
}

/// Where Undo run left a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeState {
    /// The run made it, and no undo touched it.
    Done,
    /// Undo run put the file back as it was before the change.
    Undone,
    /// The file changed after the run, so Undo run left it as it was.
    Kept,
}

impl ChangeState {
    fn suffix(self) -> Option<&'static str> {
        match self {
            Self::Done => None,
            Self::Undone => Some("undone"),
            Self::Kept => Some("kept"),
        }
    }
}

/// One file a run changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: ChangeKind,
    /// The file's workspace-relative path, with `/` between folders.
    pub path: String,
    /// The stable ID of the object the file holds, before the change or
    /// after it.
    pub object: Option<String>,
    /// The file's revision before the change; none for a new file.
    pub before: Option<String>,
    /// The file's revision after the change; none for a deleted file.
    pub after: Option<String>,
    /// The idempotency key of the call that made it.
    pub key: String,
    pub state: ChangeState,
}

/// One tool call of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallLine {
    /// The tool's name, as the model called it.
    pub tool: String,
    /// How it ended, such as `completed`, or [`STARTED`] while it runs.
    pub ended: String,
    /// Its idempotency key, for a call that may change something.
    pub key: Option<String>,
}

/// One line of a run record's body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogLine {
    Call(CallLine),
    Change(Change),
    /// A line that is neither, kept as it was.
    Malformed(String),
}

/// A run record's body, line by line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunLog {
    pub lines: Vec<LogLine>,
}

impl RunLog {
    /// Read a run record's body. Empty lines go; every other line reads as
    /// a call, a change or a malformed line.
    pub fn parse(body: &str) -> Self {
        let lines = body
            .lines()
            .map(|line| line.trim_end_matches('\r'))
            .filter(|line| !line.trim().is_empty())
            .map(parse_line)
            .collect();
        Self { lines }
    }

    /// The body, one line each, each ending in a line feed.
    pub fn serialize(&self) -> String {
        let mut body = String::new();
        for line in &self.lines {
            match line {
                LogLine::Call(call) => body.push_str(&call.to_line()),
                LogLine::Change(change) => body.push_str(&change.to_line()),
                LogLine::Malformed(text) => body.push_str(text),
            }
            body.push('\n');
        }
        body
    }

    /// The changes, in the order the run made them.
    pub fn changes(&self) -> impl DoubleEndedIterator<Item = &Change> {
        self.lines.iter().filter_map(|line| match line {
            LogLine::Change(change) => Some(change),
            _ => None,
        })
    }

    /// Whether a line breaks the format.
    pub fn is_malformed(&self) -> bool {
        self.lines
            .iter()
            .any(|line| matches!(line, LogLine::Malformed(_)))
    }

    /// The call whose key is `key`.
    pub fn call(&self, key: &str) -> Option<&CallLine> {
        self.lines.iter().find_map(|line| match line {
            LogLine::Call(call) if call.key.as_deref() == Some(key) => Some(call),
            _ => None,
        })
    }

    /// How many calls the log lists.
    pub fn calls(&self) -> usize {
        self.lines
            .iter()
            .filter(|line| matches!(line, LogLine::Call(_)))
            .count()
    }

    /// Set the line of the call `call` names by its key, or add it.
    /// Returns whether it added one.
    pub fn set_call(&mut self, call: CallLine) -> bool {
        let found = self.lines.iter_mut().find(|line| {
            matches!(line, LogLine::Call(known) if known.key.is_some() && known.key == call.key)
        });
        match found {
            Some(line) => {
                *line = LogLine::Call(call);
                false
            }
            None => {
                self.lines.push(LogLine::Call(call));
                true
            }
        }
    }
}

impl CallLine {
    pub fn to_line(&self) -> String {
        let mut line = format!("- `{}` · {}", self.tool, self.ended);
        if let Some(key) = &self.key {
            let _ = write!(line, " · key {key}");
        }
        line
    }
}

impl Change {
    pub fn to_line(&self) -> String {
        let mut line = format!("- {} `{}`", self.kind.as_str(), encode_path(&self.path));
        if let Some(object) = &self.object {
            let _ = write!(line, " · id {object}");
        }
        if let Some(before) = &self.before {
            let _ = write!(line, " · from {before}");
        }
        if let Some(after) = &self.after {
            let _ = write!(line, " · to {after}");
        }
        let _ = write!(line, " · key {}", self.key);
        if let Some(suffix) = self.state.suffix() {
            let _ = write!(line, " · {suffix}");
        }
        line
    }

    /// Whether the fields fit the kind: a new file has no revision
    /// before, a deleted one none after, an edited one both.
    fn consistent(&self) -> bool {
        match self.kind {
            ChangeKind::Created => self.before.is_none() && self.after.is_some(),
            ChangeKind::Edited => self.before.is_some() && self.after.is_some(),
            ChangeKind::Deleted => self.before.is_some() && self.after.is_none(),
        }
    }
}

fn parse_line(line: &str) -> LogLine {
    let parsed = line
        .strip_prefix("- ")
        .and_then(|rest| match rest.strip_prefix('`') {
            Some(call) => parse_call(call).map(LogLine::Call),
            None => parse_change(rest).map(LogLine::Change),
        })
        // A line reads only in the form Noura writes it.
        .filter(|parsed| match parsed {
            LogLine::Call(call) => call.to_line() == line,
            LogLine::Change(change) => change.to_line() == line,
            LogLine::Malformed(_) => false,
        });
    parsed.unwrap_or_else(|| LogLine::Malformed(line.to_owned()))
}

/// A call line after its opening backtick.
fn parse_call(rest: &str) -> Option<CallLine> {
    let (tool, rest) = rest.split_once('`')?;
    if tool.is_empty()
        || !tool
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
    {
        return None;
    }
    let rest = rest.strip_prefix(" · ")?;
    let (ended, key) = match rest.split_once(" · key ") {
        Some((ended, key)) => (ended, Some(key)),
        None => (rest, None),
    };
    if ended.is_empty() || ended.contains('·') || ended.trim() != ended {
        return None;
    }
    if key.is_some_and(|key| !is_hex64(key)) {
        return None;
    }
    Some(CallLine {
        tool: tool.to_owned(),
        ended: ended.to_owned(),
        key: key.map(str::to_owned),
    })
}

/// A change line after its leading `- `.
fn parse_change(rest: &str) -> Option<Change> {
    let (kind, rest) = rest.split_once(" `")?;
    let kind = ChangeKind::parse(kind)?;
    let (path, rest) = rest.split_once('`')?;
    let path = decode_path(path)?;
    if !valid_change_path(&path) {
        return None;
    }
    let mut change = Change {
        kind,
        path,
        object: None,
        before: None,
        after: None,
        key: String::new(),
        state: ChangeState::Done,
    };
    // Fields come in one order, each at most once.
    let mut stage = 0;
    for field in rest.strip_prefix(" · ")?.split(" · ") {
        let (name, value) = field.split_once(' ').unwrap_or((field, ""));
        let order = match name {
            "id" => 1,
            "from" => 2,
            "to" => 3,
            "key" => 4,
            "undone" | "kept" => 5,
            _ => return None,
        };
        if order <= stage {
            return None;
        }
        stage = order;
        match name {
            "id" if valid_any_object_id(value) => change.object = Some(value.to_owned()),
            "from" if is_hex64(value) => change.before = Some(value.to_owned()),
            "to" if is_hex64(value) => change.after = Some(value.to_owned()),
            "key" if is_hex64(value) => change.key = value.to_owned(),
            "undone" if value.is_empty() => change.state = ChangeState::Undone,
            "kept" if value.is_empty() => change.state = ChangeState::Kept,
            _ => return None,
        }
    }
    (stage >= 4 && change.consistent()).then_some(change)
}

fn is_hex64(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Whether `id` is a stable ID of any object type.
fn valid_any_object_id(id: &str) -> bool {
    id.rsplit_once('_').is_some_and(|(object_type, _)| {
        valid_object_type(object_type) && valid_object_id(id, object_type)
    })
}

/// Whether a change line may name `path`: a workspace-relative path with
/// no empty, `.` or `..` part, outside `.noura`.
pub fn valid_change_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && !path
            .split('/')
            .next()
            .is_some_and(|first| first.eq_ignore_ascii_case(".noura"))
}

/// The path as a change line writes it: `%`, the backtick and control
/// characters as `%` and two uppercase hex digits.
fn encode_path(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    for c in path.chars() {
        if c == '%' || c == '`' || c.is_control() {
            let mut buffer = [0u8; 4];
            for byte in c.encode_utf8(&mut buffer).bytes() {
                let _ = write!(encoded, "%{byte:02X}");
            }
        } else {
            encoded.push(c);
        }
    }
    encoded
}

/// The path a change line names, or none when its escapes break the
/// format or aren't the canonical ones.
fn decode_path(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut input = text.bytes();
    while let Some(byte) = input.next() {
        if byte == b'%' {
            let high = input.next()?;
            let low = input.next()?;
            let hex = [high, low];
            let hex = std::str::from_utf8(&hex).ok()?;
            if hex.to_ascii_uppercase() != hex {
                return None;
            }
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    (encode_path(&path) == text).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "534f039e114c72319579fb8554f07bc0b6a0118a37b191312b69b54ef10e3966";
    const REV: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    fn change(kind: ChangeKind, before: Option<&str>, after: Option<&str>) -> Change {
        Change {
            kind,
            path: "Notes/Plan `draft` 100%.md".to_owned(),
            object: Some("note_01jd8x3k9q2m7v4c6b1n0p5r8a".to_owned()),
            before: before.map(str::to_owned),
            after: after.map(str::to_owned),
            key: KEY.to_owned(),
            state: ChangeState::Done,
        }
    }

    #[test]
    fn a_change_line_round_trips() {
        for mut change in [
            change(ChangeKind::Created, None, Some(REV)),
            change(ChangeKind::Edited, Some(REV), Some(REV)),
            change(ChangeKind::Deleted, Some(REV), None),
        ] {
            for state in [ChangeState::Done, ChangeState::Undone, ChangeState::Kept] {
                change.state = state;
                let line = change.to_line();
                assert_eq!(parse_line(&line), LogLine::Change(change.clone()), "{line}");
            }
        }
    }

    #[test]
    fn a_change_that_breaks_the_format_is_malformed() {
        for line in [
            format!("- created `a.md` · from {REV} · key {KEY}"),
            format!("- edited `a.md` · to {REV} · key {KEY}"),
            format!("- deleted `a.md` · to {REV} · key {KEY}"),
            format!("- moved `a.md` · key {KEY}"),
            format!("- created `../a.md` · to {REV} · key {KEY}"),
            format!("- created `/etc/a.md` · to {REV} · key {KEY}"),
            format!("- created `.noura/undo/a.md` · to {REV} · key {KEY}"),
            format!("- created `a%60.md` · to {REV} · key {KEY} · done"),
            format!("- created `a%6x.md` · to {REV} · key {KEY}"),
            format!("- created `a.md` · key {KEY} · to {REV}"),
            format!("- created `a.md` · to {} · key {KEY}", &REV[..10]),
            format!("- created `a.md` · to {REV}"),
            format!("- created `a.md` · id nope · to {REV} · key {KEY}"),
            "Undo me".to_owned(),
        ] {
            assert!(matches!(parse_line(&line), LogLine::Malformed(_)), "{line}");
        }
    }

    #[test]
    fn call_lines_read_as_before() {
        let log = RunLog::parse(&format!(
            "- `noura__read` · completed\n- `tasks__create` · started · key {KEY}\n\n"
        ));
        assert!(!log.is_malformed());
        assert_eq!(log.calls(), 2);
        assert_eq!(log.call(KEY).unwrap().ended, STARTED);
        assert_eq!(
            log.serialize(),
            format!("- `noura__read` · completed\n- `tasks__create` · started · key {KEY}\n")
        );
    }

    #[test]
    fn a_malformed_line_keeps_its_place() {
        let body = format!("- `a` · completed\nnote to self\n- `b` · started · key {KEY}\n");
        let mut log = RunLog::parse(&body);
        assert!(log.is_malformed());
        assert_eq!(log.serialize(), body);
        log.set_call(CallLine {
            tool: "b".into(),
            ended: "completed".into(),
            key: Some(KEY.into()),
        });
        assert_eq!(
            log.serialize(),
            format!("- `a` · completed\nnote to self\n- `b` · completed · key {KEY}\n")
        );
    }
}
