//! How the journal keeps one text-mode note's [`TextFile`] without writing
//! all of it for each edit (docs/workspace-format/sync-v2.md §15).
//!
//! The file starts with a whole [`TextFile`], as every journal file does,
//! and each save after it appends a [`TextChange`]. Once the changes
//! outweigh the start, a save writes the whole file again.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sync_protocol::types::Id;

use super::text::{FileBase, TextFile, TextRecord, TextReview};
use crate::sync::journal::{Journal, JournalError, LogEnd};

/// Changes may take at least this many bytes before a save writes the whole
/// file again.
const COMPACT_FLOOR: u64 = 64 << 10;

/// A note's journal file as it is on disk.
pub(super) struct KeptText {
    pub(super) file: TextFile,
    end: LogEnd,
}

/// Everything a [`TextFile`] holds but its records and reviews.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Head {
    lineage: Id,
    balances: Vec<(u32, i64)>,
    balances_at: u64,
    stopped: bool,
    pending_since: Option<u64>,
    base: Option<FileBase>,
    last_author: Option<Id>,
}

impl Head {
    fn of(file: &TextFile) -> Self {
        Self {
            lineage: file.lineage,
            balances: file.balances.clone(),
            balances_at: file.balances_at,
            stopped: file.stopped,
            pending_since: file.pending_since,
            base: file.base,
            last_author: file.last_author,
        }
    }
}

/// What one save changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct TextChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    head: Option<Head>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reviews: Option<Vec<TextReview>>,
    /// Where the records that went stood, in rising order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    gone: Vec<usize>,
    /// The records that changed, by where they stand once those went.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    changed: Vec<(usize, TextRecord)>,
    /// The records that came, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    new: Vec<TextRecord>,
}

impl TextChange {
    /// What turns `old` into `new`, or `None` when only the whole file says
    /// it.
    fn between(old: &TextFile, new: &TextFile) -> Option<Self> {
        let mut change = Self::default();
        let head = Head::of(new);
        if head != Head::of(old) {
            change.head = Some(head);
        }
        if old.reviews != new.reviews {
            change.reviews = Some(new.reviews.clone());
        }
        let kept: HashSet<_> = new.records.iter().map(|r| r.key).collect();
        let mut rest = new.records.iter();
        let mut at = 0;
        for (index, record) in old.records.iter().enumerate() {
            if !kept.contains(&record.key) {
                change.gone.push(index);
                continue;
            }
            let now = rest.next().filter(|now| now.key == record.key)?;
            if now != record {
                change.changed.push((at, now.clone()));
            }
            at += 1;
        }
        change.new = rest.cloned().collect();
        Some(change)
    }

    /// Applies the change to `file`. Returns whether it fits.
    fn apply(self, file: &mut TextFile) -> bool {
        if let Some(head) = self.head {
            file.lineage = head.lineage;
            file.balances = head.balances;
            file.balances_at = head.balances_at;
            file.stopped = head.stopped;
            file.pending_since = head.pending_since;
            file.base = head.base;
            file.last_author = head.last_author;
        }
        if let Some(reviews) = self.reviews {
            file.reviews = reviews;
        }
        let before = file.records.len();
        if !self.gone.is_empty() {
            let mut gone = self.gone.iter().copied().peekable();
            let mut index = 0;
            file.records.retain(|_| {
                let goes = gone.next_if_eq(&index).is_some();
                index += 1;
                !goes
            });
        }
        if before - file.records.len() != self.gone.len() {
            return false;
        }
        for (at, record) in self.changed {
            let Some(place) = file.records.get_mut(at) else {
                return false;
            };
            *place = record;
        }
        file.records.extend(self.new);
        true
    }
}

impl KeptText {
    /// Reads the journal file `name`, or `None` when there is none.
    ///
    /// `whole` is what 0.7.1 called the note's file. It's the newer of the
    /// two when both exist, since [`Self::create`] removes it.
    pub(super) fn read(
        journal: &Journal,
        name: &str,
        whole: &str,
    ) -> Result<Option<Self>, JournalError> {
        if let Some(file) = journal.read(whole)? {
            return Self::create(journal, name, whole, &file).map(Some);
        }
        let Some((mut file, changes, end)) = journal.read_log::<TextFile, TextChange>(name)? else {
            return Ok(None);
        };
        for change in changes {
            if !change.apply(&mut file) {
                return Err(JournalError::Refused);
            }
        }
        Ok(Some(Self { file, end }))
    }

    /// Writes `file` as the start of the journal file `name`, in place of
    /// the one 0.7.1 called `whole`.
    pub(super) fn create(
        journal: &Journal,
        name: &str,
        whole: &str,
        file: &TextFile,
    ) -> Result<Self, JournalError> {
        let end = journal.start_log(name, file)?;
        // Until it's gone for good, the next save could lose to it.
        journal.remove_durably(whole)?;
        Ok(Self {
            file: file.clone(),
            end,
        })
    }

    /// Makes the journal file `name` hold `file`, durably. A save that
    /// changes nothing writes nothing.
    pub(super) fn store(
        &mut self,
        journal: &Journal,
        name: &str,
        file: &TextFile,
    ) -> Result<(), JournalError> {
        let change = TextChange::between(&self.file, file);
        if change.as_ref() == Some(&TextChange::default()) && self.end.whole() {
            return Ok(());
        }
        let appended = match change {
            Some(change) if self.end.appended() < self.end.start().max(COMPACT_FLOOR) => {
                journal.append_log(name, &mut self.end, &change)?
            }
            _ => false,
        };
        if !appended {
            self.end = journal.start_log(name, file)?;
        }
        self.file.clone_from(file);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sync_protocol::types::Digest;

    use crate::sync::workspace::state::OpKey;
    use crate::sync::workspace::text::Judgement;

    fn record(counter: u64) -> TextRecord {
        TextRecord {
            key: OpKey {
                device: Id([1; 16]),
                counter,
            },
            seq: None,
            digest: Digest([counter as u8; 32]),
            snapshot: false,
            lineage: Id([2; 16]),
            writer: 0,
            card_count: 1,
            covers: Vec::new(),
            weight: 10,
            epoch: 1,
            meta: Vec::new(),
            payload: Digest([3; 32]),
            blob: None,
            judgement: Judgement::Waiting,
        }
    }

    fn file(records: Vec<TextRecord>) -> TextFile {
        TextFile {
            lineage: Id([2; 16]),
            records,
            balances: Vec::new(),
            balances_at: 0,
            stopped: false,
            pending_since: None,
            reviews: Vec::new(),
            base: None,
            last_author: None,
        }
    }

    /// Any run of saves reads back as the last one, and a save that a
    /// change can't say falls back to the whole file.
    #[test]
    fn a_change_turns_one_file_into_the_next() {
        let mut state = 7u64;
        let mut random = move |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        let mut next = 1;
        let mut old = file(Vec::new());
        for _ in 0..2_000 {
            let mut new = old.clone();
            new.records.retain(|_| random(6) != 0);
            for record in &mut new.records {
                if random(5) == 0 {
                    record.seq = Some(random(1_000));
                    record.judgement = Judgement::Readable;
                }
            }
            for _ in 0..random(4) {
                new.records.push(record(next));
                next += 1;
            }
            if random(3) == 0 {
                new.balances = vec![(0, random(9) as i64)];
            }
            let json = serde_json::to_vec(&TextChange::between(&old, &new).unwrap()).unwrap();
            let change: TextChange = serde_json::from_slice(&json).unwrap();
            assert!(change.apply(&mut old));
            assert_eq!(old, new);
        }
        let swapped = file(vec![record(2), record(1)]);
        assert!(TextChange::between(&file(vec![record(1), record(2)]), &swapped).is_none());
    }
}
