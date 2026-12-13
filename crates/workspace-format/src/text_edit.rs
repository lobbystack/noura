//! Exact text replacements in a text file's bytes, as an Orb's
//! `noura__edit` makes them and as the Pi coding agent's `edit` tool
//! defines them: each old text must match exactly once in the file as it
//! was, and every byte outside the replaced ranges stays as it was.
//!
//! The file's text is matched with each CRLF read as LF, the way the
//! model reads it, and each match maps back to the bytes on disk. A
//! byte-order mark, the line endings of untouched lines and the bytes of
//! the frontmatter therefore never change. New text takes the line ending
//! most of the file's lines use.

use thiserror::Error;

/// One replacement: `old_text`, which must appear exactly once in the
/// file, becomes `new_text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEdit {
    pub old_text: String,
    pub new_text: String,
}

/// Why a set of edits changed nothing. `edit` counts from 0 in the order
/// the edits came.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EditError {
    #[error("The file isn't UTF-8 text")]
    NotText,
    #[error("No edits were given")]
    NoEdits,
    #[error("Edit {edit} has no old text")]
    EmptyOldText { edit: usize },
    #[error("The old text of edit {edit} appears nowhere in the file")]
    NotFound { edit: usize },
    #[error("The old text of edit {edit} appears {count} times in the file")]
    NotUnique { edit: usize, count: usize },
    #[error("Edit {edit} overlaps another edit")]
    Overlap { edit: usize },
}

impl EditError {
    /// The error's code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotText => "not_text",
            Self::NoEdits => "no_edits",
            Self::EmptyOldText { .. } => "empty_old_text",
            Self::NotFound { .. } => "text_not_found",
            Self::NotUnique { .. } => "text_not_unique",
            Self::Overlap { .. } => "edits_overlap",
        }
    }

    /// The edit it's about, counted from 0, when it's about one.
    pub fn edit(&self) -> Option<usize> {
        match self {
            Self::NotText | Self::NoEdits => None,
            Self::EmptyOldText { edit }
            | Self::NotFound { edit }
            | Self::NotUnique { edit, .. }
            | Self::Overlap { edit } => Some(*edit),
        }
    }
}

/// The UTF-8 byte-order mark.
const BOM: &str = "\u{feff}";

/// `bytes` with each of `edits` applied, or why none could be. Nothing is
/// applied unless every edit matches exactly once and no two overlap.
pub fn apply_edits(bytes: &[u8], edits: &[TextEdit]) -> Result<Vec<u8>, EditError> {
    if edits.is_empty() {
        return Err(EditError::NoEdits);
    }
    let raw = std::str::from_utf8(bytes).map_err(|_| EditError::NotText)?;
    let (text, map) = normalized(raw);
    let ending = if uses_crlf(raw) { "\r\n" } else { "\n" };
    // Each edit's range in the normalized text.
    let mut ranges: Vec<(usize, usize, usize)> = Vec::with_capacity(edits.len());
    for (index, edit) in edits.iter().enumerate() {
        let old = edit.old_text.replace("\r\n", "\n");
        if old.is_empty() {
            return Err(EditError::EmptyOldText { edit: index });
        }
        // Overlapping matches count, so `aa` appears twice in `aaa`.
        match (text.find(&old), count_overlapping(&text, &old)) {
            (None, _) => return Err(EditError::NotFound { edit: index }),
            (Some(at), 1) => ranges.push((at, at + old.len(), index)),
            (Some(_), count) => return Err(EditError::NotUnique { edit: index, count }),
        }
    }
    ranges.sort_unstable();
    for pair in ranges.windows(2) {
        if pair[1].0 < pair[0].1 {
            return Err(EditError::Overlap {
                edit: pair[0].2.max(pair[1].2),
            });
        }
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut copied = 0;
    for (start, end, index) in ranges {
        let (raw_start, raw_end) = (map[start], map[end]);
        out.extend_from_slice(&bytes[copied..raw_start]);
        let new = edits[index].new_text.replace("\r\n", "\n");
        out.extend_from_slice(new.replace('\n', ending).as_bytes());
        copied = raw_end;
    }
    out.extend_from_slice(&bytes[copied..]);
    Ok(out)
}

/// How many times `needle` appears in `text`, overlapping matches
/// included, so `aa` appears twice in `aaa`.
fn count_overlapping(text: &str, needle: &str) -> usize {
    let mut count = 0;
    let mut from = 0;
    while let Some(at) = text[from..].find(needle) {
        count += 1;
        let next = from + at + needle.chars().next().map_or(1, char::len_utf8);
        from = next;
    }
    count
}

/// `raw` without its byte-order mark and with each CRLF as LF, and for
/// each byte offset of that text, plus its end, the offset in `raw`.
fn normalized(raw: &str) -> (String, Vec<usize>) {
    let start = if raw.starts_with(BOM) { BOM.len() } else { 0 };
    let bytes = raw.as_bytes();
    let mut text = String::with_capacity(raw.len());
    let mut map = Vec::with_capacity(raw.len() + 1);
    let mut at = start;
    while at < bytes.len() {
        if bytes[at] == b'\r' && bytes.get(at + 1) == Some(&b'\n') {
            map.push(at);
            text.push('\n');
            at += 2;
            continue;
        }
        let ch = raw[at..].chars().next().unwrap_or_default();
        for offset in 0..ch.len_utf8() {
            map.push(at + offset);
        }
        text.push(ch);
        at += ch.len_utf8();
    }
    map.push(bytes.len());
    (text, map)
}

/// Whether most of `raw`'s line endings are CRLF. Ties go to LF.
fn uses_crlf(raw: &str) -> bool {
    let crlf = raw.matches("\r\n").count();
    let lf = raw.matches('\n').count();
    crlf * 2 > lf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(old: &str, new: &str) -> TextEdit {
        TextEdit {
            old_text: old.to_owned(),
            new_text: new.to_owned(),
        }
    }

    #[test]
    fn crlf_and_the_byte_order_mark_stay() {
        let bytes = "\u{feff}---\r\nid: a\r\n---\r\nOne\r\nTwo\r\n".as_bytes();
        let edited = apply_edits(bytes, &[edit("One\nTwo", "Uno\nDos")]).unwrap();
        assert_eq!(
            edited,
            "\u{feff}---\r\nid: a\r\n---\r\nUno\r\nDos\r\n".as_bytes()
        );
    }

    #[test]
    fn each_old_text_matches_once() {
        let bytes = b"a b a";
        assert_eq!(
            apply_edits(bytes, &[edit("a", "c")]),
            Err(EditError::NotUnique { edit: 0, count: 2 })
        );
        assert_eq!(
            apply_edits(bytes, &[edit("b", "c"), edit("z", "y")]),
            Err(EditError::NotFound { edit: 1 })
        );
        assert_eq!(
            apply_edits(b"aaa", &[edit("aa", "b")]),
            Err(EditError::NotUnique { edit: 0, count: 2 })
        );
        assert_eq!(
            apply_edits(b"abc", &[edit("ab", "x"), edit("bc", "y")]),
            Err(EditError::Overlap { edit: 1 })
        );
        assert_eq!(
            apply_edits(b"a b", &[edit("a", "1"), edit("b", "2")]).unwrap(),
            b"1 2"
        );
    }
}
