//! What you wrote in a message box. A file you picked after `@` shows as
//! its name, and goes out as a link to it. The box's text holds the name,
//! and [`Written`] remembers which bytes of it stand for which link: it
//! moves them as you type around them, and one you type inside of is
//! plain text again.

use std::{collections::VecDeque, ops::Range};

/// How many texts [`Written`] remembers, for undo to bring back.
const REMEMBERED: usize = 100;

/// The longest text after an `@` that looks for a file, in bytes.
const LONGEST: usize = 120;

/// A name in the text that stands for a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Mention {
    pub(super) range: Range<usize>,
    /// What goes out in its place, as `[[Garden]]`.
    pub(super) link: String,
}

/// The text of a message box and the files it names.
#[derive(Debug, Clone, Default)]
pub(super) struct Written {
    pub(super) text: String,
    mentions: Vec<Mention>,
    /// The texts that named a file, newest last: egui's undo brings back
    /// a text, and this what it named.
    known: VecDeque<(String, Vec<Mention>)>,
}

impl Written {
    /// `message` as it went out, with each of its `links` as a name: the
    /// link's bytes in `message`, and the name.
    pub(super) fn read(
        message: &str,
        links: impl IntoIterator<Item = (Range<usize>, String)>,
    ) -> Self {
        let mut written = Self::default();
        let mut from = 0;
        for (range, name) in links {
            let Some(before) = message.get(from..range.start) else {
                continue;
            };
            written.text.push_str(before);
            let start = written.text.len();
            written.text.push_str(&name);
            written.mentions.push(Mention {
                range: start..written.text.len(),
                link: message[range.clone()].to_owned(),
            });
            from = range.end;
        }
        written.text.push_str(&message[from..]);
        written.remember();
        written
    }

    /// The message to send: the text with a link in place of each name.
    pub(super) fn message(&self) -> String {
        let mut message = String::with_capacity(self.text.len());
        let mut from = 0;
        for mention in &self.mentions {
            message.push_str(&self.text[from..mention.range.start]);
            message.push_str(&mention.link);
            from = mention.range.end;
        }
        message.push_str(&self.text[from..]);
        message
    }

    pub(super) fn mentions(&self) -> &[Mention] {
        &self.mentions
    }

    /// The text was `before`, and something edited it since: move what it
    /// names along.
    pub(super) fn edited(&mut self, before: &str) {
        if self.text == before || (self.mentions.is_empty() && self.known.is_empty()) {
            return;
        }
        let known = self.known.iter().rev().find(|(text, _)| *text == self.text);
        self.mentions = match known {
            Some((_, mentions)) => mentions.clone(),
            None => moved(before, &self.mentions, &self.text),
        };
        self.remember();
    }

    /// Put `name` and a space in place of the bytes `range`, standing for
    /// `link`. Returns the byte after them.
    pub(super) fn mention(&mut self, range: Range<usize>, name: &str, link: &str) -> usize {
        let before = self.text.clone();
        self.known
            .push_back((before.clone(), self.mentions.clone()));
        let after = self.text[range.end..].chars().next();
        let space = if after.is_some_and(char::is_whitespace) {
            ""
        } else {
            " "
        };
        self.text
            .replace_range(range.clone(), &format!("{name}{space}"));
        self.mentions = moved(&before, &self.mentions, &self.text);
        let end = range.start + name.len();
        self.mentions.push(Mention {
            range: range.start..end,
            link: link.to_owned(),
        });
        self.mentions.sort_by_key(|mention| mention.range.start);
        self.remember();
        end + 1
    }

    /// The bytes `range` with the files they name whole.
    pub(super) fn part(&self, range: Range<usize>) -> Self {
        let inside = self
            .mentions
            .iter()
            .filter(|mention| range.start <= mention.range.start && mention.range.end <= range.end);
        Self {
            text: self.text[range.clone()].to_owned(),
            mentions: inside
                .map(|mention| Mention {
                    range: mention.range.start - range.start..mention.range.end - range.start,
                    link: mention.link.clone(),
                })
                .collect(),
            known: VecDeque::new(),
        }
    }

    /// Put `part` in place of the bytes `range`. Returns the byte after it.
    pub(super) fn put(&mut self, range: Range<usize>, part: &Self) -> usize {
        let before = self.text.clone();
        self.known
            .push_back((before.clone(), self.mentions.clone()));
        self.text.replace_range(range.clone(), &part.text);
        // Not `moved`: pasting a text beside its like leaves two places
        // the edit could be.
        let end = range.start + part.text.len();
        self.mentions.retain_mut(|mention| {
            if mention.range.start >= range.end {
                let shift = |byte: usize| byte - range.end + end;
                mention.range = shift(mention.range.start)..shift(mention.range.end);
                return true;
            }
            mention.range.end <= range.start
        });
        self.mentions
            .extend(part.mentions.iter().map(|mention| Mention {
                range: mention.range.start + range.start..mention.range.end + range.start,
                link: mention.link.clone(),
            }));
        self.mentions.sort_by_key(|mention| mention.range.start);
        self.remember();
        end
    }

    fn remember(&mut self) {
        if self.mentions.is_empty() && self.known.is_empty() {
            return;
        }
        self.known
            .push_back((self.text.clone(), self.mentions.clone()));
        while self.known.len() > REMEMBERED {
            self.known.pop_front();
        }
    }

    /// The `@` word the caret at the byte `caret` ends, from its `@`.
    pub(super) fn word_at(&self, caret: usize) -> Option<Range<usize>> {
        let line = self.text.get(..caret)?;
        let at = line
            .rfind(['@', '\n'])
            .filter(|at| line[*at..].starts_with('@'))?;
        let typed = &line[at + 1..];
        let starts = line[..at]
            .chars()
            .next_back()
            .is_none_or(|before| before.is_whitespace() || "([{\"'“‘«¿¡—–".contains(before));
        let named = self
            .mentions
            .iter()
            .any(|mention| mention.range.end > at && mention.range.start < caret);
        (starts && !named && typed.len() <= LONGEST && !typed.starts_with(char::is_whitespace))
            .then_some(at..caret)
    }
}

/// Where `mentions` of the text `before` are in `after`, which one edit
/// made of it. One the edit touched is gone.
pub(super) fn moved(before: &str, mentions: &[Mention], after: &str) -> Vec<Mention> {
    if mentions.is_empty() {
        return Vec::new();
    }
    let same = |left: &mut dyn Iterator<Item = char>, right: &mut dyn Iterator<Item = char>| {
        left.zip(right)
            .take_while(|(left, right)| left == right)
            .map(|(char, _)| char.len_utf8())
            .sum::<usize>()
    };
    let start = same(&mut before.chars(), &mut after.chars());
    let end = same(
        &mut before[start..].chars().rev(),
        &mut after[start..].chars().rev(),
    );
    let kept = before.len() - end;
    mentions
        .iter()
        .filter_map(|mention| {
            let Range {
                start: from,
                end: to,
            } = mention.range;
            let range = if to <= start {
                from..to
            } else if from >= kept {
                from + after.len() - before.len()..to + after.len() - before.len()
            } else {
                return None;
            };
            Some(Mention {
                range,
                link: mention.link.clone(),
            })
        })
        .collect()
}

/// `name` cut in its middle to at most `keep` characters around an
/// ellipsis, its extension whole when that leaves room for a start.
pub(super) fn shortened(name: &str, keep: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= keep {
        return name.to_owned();
    }
    let extension = name
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map_or(0, |(_, extension)| extension.chars().count() + 1);
    let room = keep.saturating_sub(1);
    // A few letters before the extension tell "Plan 1.pdf" from "Plan 2.pdf".
    let tail = (extension + 3)
        .min(room.saturating_sub(1))
        .max(extension.min(room / 2));
    let mut end = chars.len() - tail;
    // An accent of its own stays with its letter.
    while chars
        .get(end)
        .is_some_and(|char| ('\u{300}'..='\u{36f}').contains(char))
    {
        end += 1;
    }
    let start: String = chars[..room - tail].iter().collect();
    let tail: String = chars[end..].iter().collect();
    format!("{}…{tail}", start.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Written {
        Written {
            text: text.to_owned(),
            ..Written::default()
        }
    }

    fn word(text: &str) -> Option<&str> {
        typed(text).word_at(text.len()).map(|range| &text[range])
    }

    #[test]
    fn an_at_opens_only_where_a_word_starts() {
        for (text, found) in [
            ("@", Some("@")),
            ("@gar", Some("@gar")),
            ("Read @été", Some("@été")),
            ("Read (@soil no", Some("@soil no")),
            ("one\n@two", Some("@two")),
            ("me@example.com", None),
            ("write me@", None),
            ("é@a", None),
            ("noon @ home", None),
            ("@one\ntwo", None),
            ("plain", None),
        ] {
            assert_eq!(word(text), found, "{text:?}");
        }
    }

    #[test]
    fn a_picked_name_goes_out_as_its_link_and_follows_the_text() {
        let mut written = typed("Read @gar please");
        let end = written.mention(5..9, "Garden", "[[Notes/Garden]]");
        assert_eq!(written.text, "Read Garden please");
        assert_eq!(end, 12);
        assert_eq!(written.message(), "Read [[Notes/Garden]] please");
        // No menu inside a name.
        assert_eq!(written.word_at(11), None);

        let edit = |written: &mut Written, text: &str| {
            let before = std::mem::replace(&mut written.text, text.to_owned());
            written.edited(&before);
        };
        edit(&mut written, "Ré: Read Garden please");
        edit(&mut written, "Ré: Read Garden, please");
        assert_eq!(written.message(), "Ré: Read [[Notes/Garden]], please");
        // Typing in it makes it plain, and undo names the file again.
        edit(&mut written, "Ré: Read Garxden, please");
        assert_eq!(written.message(), "Ré: Read Garxden, please");
        edit(&mut written, "Ré: Read Garden, please");
        assert_eq!(written.message(), "Ré: Read [[Notes/Garden]], please");
        edit(&mut written, "Read @gar please");
        assert_eq!(written.message(), "Read @gar please");
    }

    #[test]
    fn a_message_reads_back_as_names() {
        let message = "See [[Garden]] and [[Soil|the soil]].";
        let written = Written::read(
            message,
            [
                (4..14, "Garden".to_owned()),
                (19..36, "the soil".to_owned()),
            ],
        );
        assert_eq!(written.text, "See Garden and the soil.");
        assert_eq!(written.message(), message);
    }

    #[test]
    fn a_long_name_keeps_its_start_and_its_extension() {
        assert_eq!(shortened("photo.png", 12), "photo.png");
        assert_eq!(
            shortened("Quarterly report 2026.pdf", 16),
            "Quarterl…026.pdf"
        );
        assert_eq!(shortened("no extension at all", 10), "no ext…all");
        for keep in 1..30 {
            let short = shortened("Re\u{301}sume\u{301} de l'e\u{301}te\u{301}.markdown", keep);
            assert!(short.chars().count() <= keep.max(1), "{keep}: {short}");
        }
    }
}
