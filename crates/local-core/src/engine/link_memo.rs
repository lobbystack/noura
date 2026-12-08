//! The Markdown files that link reads read last, kept in memory so the
//! Links panel can draw again without reading them again.
//!
//! An entry holds a file's bytes at one revision, with the size and
//! modification time the file had when the engine read it. A link read
//! uses an entry only when the index records that revision for the file,
//! or the caller of [`super::WorkspaceEngine::link_text`] names it, and
//! the file on disk still has that size and modification time, so an
//! edit the index hasn't seen yet still reads the file again. The memo
//! never holds the only copy of anything: the files are canonical, and an
//! entry nobody uses again is dropped, least recently used first, once
//! the entries hold more than [`LINK_MEMO_BYTES`].

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// How many bytes of text the memo keeps at most.
pub(super) const LINK_MEMO_BYTES: usize = 64 * 1024 * 1024;

/// A file's size in bytes and modification time in nanoseconds, as the
/// engine found them before it read the file.
pub(super) type FileStamp = (u64, i64);

/// A Markdown file's text as a link read found it.
pub(crate) struct LinkFile {
    /// The revision of the file's bytes.
    pub(super) revision: String,
    /// The file's text as [`super::WorkspaceEngine::read_raw_markdown`]
    /// gives it: without a byte-order mark, with LF for each CRLF.
    pub(super) text: Arc<str>,
    /// The file's bytes, when they differ from the text.
    raw: Option<Vec<u8>>,
    stamp: FileStamp,
}

impl LinkFile {
    /// The file that holds `bytes`, or `None` when they aren't UTF-8.
    pub(super) fn new(bytes: Vec<u8>, stamp: FileStamp) -> Option<Self> {
        let revision = workspace_format::revision(&bytes);
        let (text, _) = workspace_format::raw_text::split_raw_bytes(&bytes).ok()?;
        let raw = (text.as_bytes() != bytes.as_slice()).then_some(bytes);
        Some(Self {
            revision,
            text: text.into(),
            raw,
            stamp,
        })
    }

    /// The file's bytes as they are on disk.
    pub(super) fn bytes(&self) -> &[u8] {
        self.raw.as_deref().unwrap_or(self.text.as_bytes())
    }

    /// How many bytes the entry counts for.
    fn size(&self) -> usize {
        self.text.len() + self.raw.as_ref().map_or(0, Vec::len)
    }
}

/// The files link reads read last, by path.
pub(super) struct LinkMemo {
    entries: HashMap<String, Entry>,
    /// Each entry's path by the turn it was last used, oldest first.
    order: BTreeMap<u64, String>,
    size: usize,
    limit: usize,
    turn: u64,
}

struct Entry {
    file: Arc<LinkFile>,
    turn: u64,
}

impl Default for LinkMemo {
    fn default() -> Self {
        Self::with_limit(LINK_MEMO_BYTES)
    }
}

impl LinkMemo {
    pub(super) fn with_limit(limit: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: BTreeMap::new(),
            size: 0,
            limit,
            turn: 0,
        }
    }

    /// The file at `path` when the memo holds it at `revision` and the
    /// file on disk still has `stamp`.
    pub(super) fn get(
        &mut self,
        path: &str,
        revision: &str,
        stamp: FileStamp,
    ) -> Option<Arc<LinkFile>> {
        self.turn += 1;
        let turn = self.turn;
        let entry = self.entries.get_mut(path)?;
        if entry.file.revision != revision || entry.file.stamp != stamp {
            return None;
        }
        self.order.remove(&entry.turn);
        entry.turn = turn;
        self.order.insert(turn, path.to_owned());
        Some(entry.file.clone())
    }

    /// Keep `file` as the file at `path`, in place of what the memo held
    /// for it, and drop the least recently used entries past the limit.
    /// A file larger than the limit isn't kept.
    pub(super) fn insert(&mut self, path: &str, file: Arc<LinkFile>) {
        self.forget(path);
        if file.size() > self.limit {
            return;
        }
        self.turn += 1;
        self.size += file.size();
        self.order.insert(self.turn, path.to_owned());
        self.entries.insert(
            path.to_owned(),
            Entry {
                file,
                turn: self.turn,
            },
        );
        while self.size > self.limit {
            let Some((_, oldest)) = self.order.pop_first() else {
                break;
            };
            if let Some(entry) = self.entries.remove(&oldest) {
                self.size -= entry.file.size();
            }
        }
    }

    /// Drop what the memo holds for `path`.
    pub(super) fn forget(&mut self, path: &str) {
        if let Some(entry) = self.entries.remove(path) {
            self.order.remove(&entry.turn);
            self.size -= entry.file.size();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str, stamp: FileStamp) -> Arc<LinkFile> {
        Arc::new(LinkFile::new(text.as_bytes().to_vec(), stamp).unwrap())
    }

    #[test]
    fn an_entry_serves_only_its_revision_and_stamp() {
        let mut memo = LinkMemo::default();
        let one = file("one", (3, 1));
        memo.insert("a.md", one.clone());
        assert!(memo.get("a.md", &one.revision, (3, 1)).is_some());
        assert!(memo.get("a.md", "other", (3, 1)).is_none());
        assert!(memo.get("a.md", &one.revision, (3, 2)).is_none());
        assert!(memo.get("b.md", &one.revision, (3, 1)).is_none());
        memo.forget("a.md");
        assert!(memo.get("a.md", &one.revision, (3, 1)).is_none());
        assert_eq!(memo.size, 0);
    }

    #[test]
    fn the_least_recently_used_entry_goes_first() {
        let mut memo = LinkMemo::with_limit(8);
        let (a, b, c) = (
            file("aaa", (3, 0)),
            file("bbb", (3, 0)),
            file("ccc", (3, 0)),
        );
        memo.insert("a.md", a.clone());
        memo.insert("b.md", b.clone());
        assert!(memo.get("a.md", &a.revision, (3, 0)).is_some());
        memo.insert("c.md", c.clone());
        assert!(memo.get("b.md", &b.revision, (3, 0)).is_none());
        assert!(memo.get("a.md", &a.revision, (3, 0)).is_some());
        assert!(memo.get("c.md", &c.revision, (3, 0)).is_some());
        assert_eq!(memo.size, 6);
        // A file larger than the whole memo isn't kept.
        memo.insert("big.md", file("123456789", (9, 0)));
        assert!(!memo.entries.contains_key("big.md"));
        assert_eq!(memo.size, 6);
    }

    #[test]
    fn text_without_crlf_or_a_byte_order_mark_is_kept_once() {
        let plain = file("one\ntwo\n", (8, 0));
        assert_eq!(plain.size(), 8);
        assert_eq!(plain.bytes(), b"one\ntwo\n");
        let windows = LinkFile::new(b"\xef\xbb\xbfone\r\n".to_vec(), (8, 0)).unwrap();
        assert_eq!(&*windows.text, "one\n");
        assert_eq!(windows.bytes(), b"\xef\xbb\xbfone\r\n");
        assert!(LinkFile::new(vec![0xff], (1, 0)).is_none());
    }
}
