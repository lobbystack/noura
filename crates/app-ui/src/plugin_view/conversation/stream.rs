//! The pace of an answer that streams in. A provider sends it in bursts;
//! the words come out evenly instead, a little behind what arrived, and
//! Markdown that is still half written shows as what it will be.
//!
//! The pace follows OpenCode's desktop client:
//! `docs/provenance/opencode.md`.

use std::borrow::Cow;

/// An answer whose first words are longer than this came whole, so it
/// shows whole.
const WHOLE: usize = 256;

/// How long the rest takes to come out once the answer ended, in seconds.
const DRAIN: f64 = 0.09;

/// How long a block's marker or a table's row waits for the rest of it, in
/// seconds.
const HOLD: f64 = 0.18;

/// The longest step the pace takes, in seconds.
const LONGEST_STEP: f64 = 0.14;

/// How much of an answer shows.
#[derive(Debug, Clone, Default)]
pub(super) struct Stream {
    length: usize,
    /// How many bytes may show, as the pace counts them, and how many do:
    /// up to the end of a word.
    at: f64,
    shown: usize,
    /// Bytes a second, now and as they arrive.
    rate: f64,
    arrives: f64,
    /// The usual time between two bursts.
    gap: f64,
    arrived: f64,
    /// Whether more text ever came.
    grew: bool,
    time: f64,
    /// When the answer ended, and what showed then.
    ended: Option<(f64, f64)>,
}

impl Stream {
    /// A text first drawn at `time`. It comes out word by word only when
    /// `fresh`: it began while the conversation showed.
    pub fn new(text: &str, fresh: bool, time: f64) -> Self {
        let length = text.len();
        let all = !fresh || length > WHOLE;
        let rate = (length as f64 / 0.08).clamp(90.0, 420.0);
        Self {
            length,
            at: if all { length as f64 } else { 0.0 },
            shown: if all { length } else { 0 },
            rate,
            arrives: rate,
            gap: 0.065,
            arrived: time,
            grew: false,
            time,
            ended: None,
        }
    }

    /// Move on to `time`, with `text` as it stands and the run still
    /// `live` or not. Returns how many bytes of `text` show.
    pub fn follow(&mut self, text: &str, live: bool, time: f64) -> usize {
        let length = text.len();
        let step = (time - self.time).clamp(0.0, LONGEST_STEP);
        self.time = time;
        if length < self.length {
            // Another text took its place.
            *self = Self::new(text, false, time);
            return length;
        }
        if length > self.length {
            let gap = (time - self.arrived).clamp(0.016, 0.35);
            let burst = ((length - self.length) as f64 / gap).clamp(24.0, 2400.0);
            self.arrives += (burst - self.arrives) * (1.0 - (-gap / 0.28).exp());
            self.gap = self.gap * 0.65 + gap * 0.35;
            self.arrived = time;
            self.grew = true;
            self.length = length;
        }
        let whole = length as f64;
        if live {
            self.ended = None;
            if self.at < whole {
                self.at = (self.at + self.pace(whole, step, time) * step).min(whole);
            }
        } else if self.at < whole {
            let (since, from) = *self.ended.get_or_insert((time, self.at));
            let share = ((time - since) / DRAIN).min(1.0);
            self.at = from + (whole - from) * share;
        }
        let rest = !live || time - self.arrived > HOLD;
        self.shown = if self.at >= whole && rest {
            length
        } else {
            words(text, self.at as usize).max(self.shown)
        };
        self.shown
    }

    /// Whether words that arrived still wait to show.
    pub fn behind(&self) -> bool {
        self.shown < self.length
    }

    /// Whether more of the text came since it first showed.
    pub fn grew(&self) -> bool {
        self.grew
    }

    /// Whether the text grew a moment ago, so its height may still move.
    pub fn grows(&self, time: f64) -> bool {
        self.behind() || self.grew && time - self.arrived < 0.5
    }

    /// How fast words come out now: as fast as they arrive, faster while
    /// more wait than a burst holds, and slower as they run out.
    fn pace(&mut self, whole: f64, step: f64, time: f64) -> f64 {
        let quiet = (time - self.arrived - self.gap * 1.25).clamp(0.0, step);
        if quiet > 0.0 {
            self.arrives = (self.arrives * (-quiet / 0.45).exp()).max(24.0);
        }
        let waits = whole - self.at;
        let spread = (self.gap * 1.45).clamp(0.075, 0.260);
        let kept = self.arrives * (self.gap * 0.65).clamp(0.025, 0.140);
        let wanted = if waits >= kept {
            self.arrives + (waits - kept) / spread
        } else {
            (self.arrives * waits / kept.max(8.0))
                .max(waits / spread)
                .max(18.0)
        };
        let ease = if wanted > self.rate { 0.065 } else { 0.140 };
        self.rate += (wanted - self.rate) * (1.0 - (-step / ease).exp());
        self.rate
    }
}

/// `at` moved back to the end of a word, and to before a block that has
/// only its marker, such as `- `, or half a row of a table.
fn words(text: &str, at: usize) -> usize {
    let mut end = at.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let ends_word = text[end..].chars().next().is_none_or(char::is_whitespace);
    if !ends_word {
        let start = text[..end]
            .rfind(|character: char| character.is_whitespace())
            .map_or(0, |space| space + 1);
        // A long word, such as an address, or a language without spaces
        // shows as it comes.
        if end - start < 16 {
            end = start;
        }
    }
    loop {
        let start = text[..end].rfind('\n').map_or(0, |line| line + 1);
        let line = text[start..end].trim();
        let waits = if line.starts_with('|') {
            // A table's row comes whole, and its header with the line that
            // makes it a table.
            let before = text[..start].trim_end().rsplit('\n').next();
            let header = !before.is_some_and(|line| line.trim_start().starts_with('|'));
            header || !text[end..].starts_with('\n')
        } else {
            bare(line)
        };
        if !waits {
            return end;
        }
        if start == 0 {
            return 0;
        }
        end = start - 1;
    }
}

/// Whether `line` only opens a block, so it would show a bullet or a bar
/// with nothing after it.
fn bare(line: &str) -> bool {
    let number = line.strip_suffix(['.', ')']).unwrap_or(line);
    line.bytes().all(|byte| byte == b'#')
        || (line.starts_with("```") && !line.contains(' '))
        || matches!(line, "-" | "*" | "+" | ">" | "--" | "---" | "**")
        || (number.len() <= 4 && number.bytes().all(|byte| byte.is_ascii_digit()))
}

/// `text`, the start of an answer, with the emphasis, code or link its
/// last line leaves open closed, so its marks never flash as characters.
pub(super) fn closed(text: &str) -> Cow<'_, str> {
    let fences = text
        .lines()
        .filter(|line| line.trim_start().starts_with("```"))
        .count();
    if fences % 2 == 1 {
        return Cow::Borrowed(text);
    }
    let line = text.rfind('\n').map_or(0, |line| line + 1);
    let last = &text[line..];
    let mut open: Vec<(&str, usize)> = Vec::new();
    let mut link = None;
    let mut at = 0;
    while let Some(character) = last[at..].chars().next() {
        let rest = &last[at..];
        let in_code = open.last().is_some_and(|(mark, _)| *mark == "`");
        let mark = if character == '\\' && !in_code {
            at += 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            continue;
        } else if character == '`' {
            Some("`")
        } else if in_code {
            None
        } else if rest.starts_with("**") {
            Some("**")
        } else if rest.starts_with("~~") {
            Some("~~")
        } else if character == '*' {
            Some("*")
        } else {
            match character {
                '[' => link = Some(at),
                ')' if link.is_some_and(|link| last[link..at].contains("](")) => link = None,
                ']' if !rest.starts_with("](") && rest.len() > 1 => link = None,
                _ => {}
            }
            None
        };
        let Some(mark) = mark else {
            at += character.len_utf8();
            continue;
        };
        let after = rest[mark.len()..].chars().next();
        match open.iter().rposition(|(opened, _)| *opened == mark) {
            Some(opened) => open.truncate(opened),
            // A mark before a space opens nothing: a bullet, or a product.
            None if after.is_some_and(char::is_whitespace) => {}
            None => open.push((mark, at)),
        }
        at += mark.len();
    }
    if open.is_empty() && link.is_none() {
        return Cow::Borrowed(text);
    }
    let mut shown = last.to_owned();
    if let Some(link) = link {
        // Only the words of a link whose address is still coming.
        let label = &last[link + 1..];
        let label = label.split("](").next().unwrap_or(label);
        let label = label.strip_suffix(']').unwrap_or(label).to_owned();
        shown.truncate(link);
        shown.push_str(&label);
        open.retain(|(_, opened)| *opened < link);
    }
    for (mark, opened) in open.into_iter().rev() {
        if shown.len() <= opened + mark.len() {
            shown.truncate(opened);
        } else {
            shown.truncate(shown.trim_end().len());
            // `**bold*` has half of its closing mark.
            if mark == "**" && shown.ends_with('*') && !shown.ends_with("**") {
                shown.pop();
            }
            shown.push_str(mark);
        }
    }
    Cow::Owned(format!("{}{shown}", &text[..line]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of `text` shows on each of 120 frames a second, as it
    /// arrives in `burst` bytes every `every` seconds.
    fn paced(text: &str, burst: usize, every: f64) -> Vec<usize> {
        let mut stream = Stream::new(&text[..burst], true, 0.0);
        let mut seen = Vec::new();
        for frame in 0..5000 {
            let time = f64::from(frame) / 120.0;
            let sent = (burst * (1 + (time / every) as usize)).min(text.len());
            seen.push(stream.follow(&text[..sent], sent < text.len(), time));
            if seen.last() == Some(&text.len()) {
                break;
            }
        }
        seen
    }

    #[test]
    fn bursts_come_out_evenly_and_all_of_them_do() {
        let text = "Water the beds in the morning. ".repeat(40);
        let seen = paced(&text, 60, 0.25);
        assert_eq!(seen.last(), Some(&text.len()));
        assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]));
        // 60 bytes arrive at once, and never more than a few words show at
        // once until the end, which comes out within 90 ms.
        let most = seen
            .windows(2)
            .take(seen.len() - 13)
            .map(|pair| pair[1] - pair[0])
            .max()
            .unwrap();
        assert!(most <= 20, "{most}");
    }

    #[test]
    fn an_answer_that_was_there_or_came_whole_shows_whole() {
        let text = "Water the beds. ".repeat(20);
        let mut old = Stream::new("Done.", false, 0.0);
        assert_eq!(old.follow("Done.", false, 0.0), 5);
        assert!(!old.behind());
        let mut whole = Stream::new(&text, true, 0.0);
        assert_eq!(whole.follow(&text, true, 0.0), text.len());
    }

    #[test]
    fn a_word_shows_whole_and_a_marker_with_its_item() {
        assert_eq!(words("Water the beds", 8), 6);
        assert_eq!(words("Water the beds", 9), 9);
        assert_eq!(words("Plan:\n- Tomatoes", 8), 5);
        assert_eq!(words("Plan:\n- Tomatoes", 16), 16);
        assert_eq!(words("Plan:\n12. Basil", 9), 5);
        let table = "Pots:\n| Plant | Pot |\n|---|---|\n| Basil | 20 cm |\n";
        assert_eq!(words(table, 16), 5);
        assert_eq!(words(table, 27), 5);
        assert_eq!(words(table, 34), 31);
        assert_eq!(words(table, 45), 31);
        assert_eq!(words(table, table.len()), 49);
        // No break to wait for.
        let address = "https://example.com/a/long/address";
        assert_eq!(words(address, 20), 20);
        assert_eq!(words("\u{6c34}\u{6c34}", 4), 0);
    }

    #[test]
    fn half_written_marks_show_as_what_they_will_be() {
        for (half, shown) in [
            ("Use **warm", "Use **warm**"),
            ("Use **warm*", "Use **warm**"),
            ("Use **", "Use "),
            ("Use `cargo te", "Use `cargo te`"),
            ("Use *warm and **dry", "Use *warm and **dry***"),
            ("See [the gui", "See the gui"),
            ("See [the guide](https://exa", "See the guide"),
            ("See [the guide](https://example.com) now", ""),
            ("2 * 3 and a [box] here", ""),
            ("* a bullet", ""),
            ("a \\*star", ""),
            ("```\nlet a = **b", ""),
            ("**One**\nand *two", "**One**\nand *two*"),
        ] {
            let wanted = if shown.is_empty() { half } else { shown };
            assert_eq!(closed(half), wanted, "{half}");
        }
    }
}
