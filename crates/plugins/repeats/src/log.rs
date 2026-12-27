//! What someone did with a repeating task's dates, one line each, as the
//! file's `repeat_log` holds them: `2026-12-21 done 2026-12-21T14:03:00Z`.

use jiff::{Timestamp, civil::Date};
use serde_json::Value;

/// The most lines a file keeps. The oldest go first.
pub const MOST: usize = 1_000;

/// What happened to one date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Did {
    Done,
    Skipped,
}

/// One date someone completed or skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The date it was due.
    pub day: Date,
    pub did: Did,
    /// When it happened.
    pub at: Timestamp,
}

impl Entry {
    /// The entry `line` holds, or `None` for a line Noura didn't write.
    pub fn parse(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let day = words.next()?.parse().ok()?;
        let did = match words.next()? {
            "done" => Did::Done,
            "skipped" => Did::Skipped,
            _ => return None,
        };
        let at = words.next()?.parse().ok()?;
        words.next().is_none().then_some(Self { day, did, at })
    }

    /// The line as a file holds it.
    pub fn text(&self) -> String {
        let did = match self.did {
            Did::Done => "done",
            Did::Skipped => "skipped",
        };
        format!(
            "{} {did} {}",
            self.day,
            self.at.strftime("%Y-%m-%dT%H:%M:%SZ")
        )
    }
}

/// The lines `held` holds, the value of a file's `repeat_log`. One that
/// isn't a list counts as a line, so nothing in the file gets lost.
pub fn lines(held: Option<&Value>) -> Vec<Value> {
    match held {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(lines)) => lines.clone(),
        Some(other) => vec![other.clone()],
    }
}

/// `lines` with `entry` after them. Lines Noura can't read stay.
pub fn with(mut lines: Vec<Value>, entry: &Entry) -> Vec<Value> {
    lines.push(entry.text().into());
    let extra = lines.len().saturating_sub(MOST);
    lines.drain(..extra);
    lines
}
