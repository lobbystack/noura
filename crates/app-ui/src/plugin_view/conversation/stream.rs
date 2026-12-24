//! How an answer appears as it arrives, and Markdown that is still half
//! written.

use std::borrow::Cow;

use unicode_segmentation::UnicodeSegmentation as _;

/// What arrives should last until a little after the next piece is due, so
/// the words don't run out in between: this many times the usual gap.
const STRETCH: f64 = 1.3;

/// The usual gap between two pieces before any is known, in seconds, and
/// the longest one to plan for. A longer one is a pause, not a pace.
const FIRST_WAIT: f64 = 0.25;
const MOST_WAIT: f64 = 0.65;

/// The least time a piece is spread over, in seconds. Pieces that come
/// faster than this read as one stream.
const LEAST: f64 = 0.2;

/// How long the pace takes to follow a change, in seconds, so it never
/// lurches.
const EASE: f64 = 0.12;

/// The provider has paused after this many of its usual gaps, but no
/// sooner or later than this, in seconds.
const QUIET: f64 = 2.5;
const QUIET_LEAST: f64 = 0.35;
const QUIET_MOST: f64 = 0.7;

/// No text waits longer than this after it arrived, in seconds, once
/// nothing follows it.
const MOST_HELD: f64 = 0.95;

/// How long what remains takes to show once the run ended, in seconds.
const FINISH: f64 = 0.25;

/// After this long without a frame, in seconds, nobody watched, and all of
/// the text shows.
const AWAY: f64 = 1.0;

/// An answer that starts with this many blank lines or bytes is one that
/// came whole.
const WHOLE_BREAKS: usize = 2;
const WHOLE_BYTES: usize = 600;

/// A word longer than this many characters, such as a web address, shows
/// in parts.
const LONG_WORD: usize = 32;

/// How much of an answer shows. Text arrives in bursts, and this lets it
/// out word by word at the pace it comes in on average.
#[derive(Debug, Clone, Default)]
pub(super) struct Stream {
    /// How many bytes show, and how many came.
    shown: usize,
    received: usize,
    grew: bool,
    live: bool,
    /// When it was last asked, and when text last came.
    time: f64,
    arrived: f64,
    /// When the run ended, if it did.
    ended: Option<f64>,
    /// The usual time between two pieces.
    gap: f64,
    /// Bytes a second: now, and where that is going.
    pace: f64,
    aim: f64,
    /// Bytes that may show, saved up for the next word.
    credit: f64,
}

impl Stream {
    pub fn new(text: &str, fresh: bool, time: f64) -> Self {
        let mut stream = Self {
            received: text.len(),
            live: fresh,
            time,
            // Text that was there already isn't arriving.
            arrived: if fresh { time } else { f64::NEG_INFINITY },
            gap: FIRST_WAIT,
            ..Self::default()
        };
        if !fresh || came_whole(text) {
            stream.shown = text.len();
        }
        stream.plan();
        stream
    }

    /// How many bytes of `text`, all that came so far, show at `time`.
    pub fn follow(&mut self, text: &str, live: bool, time: f64) -> usize {
        let since = (time - self.time).max(0.0);
        self.time = time;
        self.live = live;
        if text.len() == self.received && !self.behind() {
            return self.shown;
        }
        // A clock that went back must not make text wait for it.
        self.arrived = self.arrived.min(time);
        // The text can be another one than before.
        self.shown = text.floor_char_boundary(self.shown);
        if text.len() != self.received {
            self.arrive(text, time);
        }
        self.finish(live, time);
        let over = self.ended.is_some_and(|ended| time - ended >= FINISH);
        if since > AWAY || over || time - self.arrived >= MOST_HELD {
            self.shown = text.len();
        }
        if self.behind() {
            self.pace += (self.aim - self.pace) * (1.0 - (-since / EASE).exp());
            self.credit += self.pace * since;
            self.spend(text, live && time - self.arrived < self.quiet());
        }
        if !self.behind() {
            self.credit = 0.0;
        }
        self.shown
    }

    /// Whether text that came is still hidden.
    pub fn behind(&self) -> bool {
        self.shown < self.received
    }

    /// Whether more text came after the first.
    pub fn grew(&self) -> bool {
        self.grew
    }

    /// Whether the answer is still being written: some of it is hidden, or
    /// more came a moment ago.
    pub fn grows(&self, time: f64) -> bool {
        self.behind() || (self.live && self.grew() && time - self.arrived < self.quiet())
    }

    /// What to draw of `text` at `time`. While it's being written, its
    /// half-written marks look like what they will be. Once it pauses, it
    /// reads exactly as the model wrote it, though the run may go on.
    pub fn draw<'a>(&mut self, text: &'a str, live: bool, time: f64) -> Cow<'a, str> {
        let shown = &text[..self.follow(text, live, time)];
        if self.grows(time) {
            closed(shown)
        } else {
            Cow::Borrowed(shown)
        }
    }

    /// How long without text means that the provider paused.
    fn quiet(&self) -> f64 {
        (self.gap * QUIET).clamp(QUIET_LEAST, QUIET_MOST)
    }

    /// Take in `text`, which isn't as long as it was.
    fn arrive(&mut self, text: &str, time: f64) {
        let gap = time - self.arrived;
        if self.received == 0 {
            if came_whole(text) {
                self.shown = text.len();
            }
        } else if gap <= 2.0 * MOST_WAIT {
            // A longer gap counts sooner than a shorter one: running out of
            // words shows more than having some to spare.
            let share = if gap > self.gap { 0.8 } else { 0.15 };
            self.gap += (gap.min(MOST_WAIT) - self.gap) * share;
        }
        self.grew = true;
        self.received = text.len();
        self.arrived = time;
        self.plan();
    }

    /// Aim for the pace at which what's hidden lasts until the next piece.
    fn plan(&mut self) {
        let hidden = (self.received - self.shown) as f64;
        self.aim = hidden / (self.gap * STRETCH).max(LEAST);
        if self.pace == 0.0 {
            self.pace = self.aim;
        }
    }

    /// Hurry what's left once the run ended.
    fn finish(&mut self, live: bool, time: f64) {
        if live {
            self.ended = None;
            return;
        }
        let ended = self.ended.get_or_insert(time).min(time);
        self.ended = Some(ended);
        let left = (ended + FINISH - time).max(0.001);
        let hidden = (self.received - self.shown) as f64;
        self.aim = self.aim.max(hidden / left);
        self.pace = self.pace.max(self.aim);
    }

    /// Show the words the credit is enough for. While more text is on its
    /// way, `waits`, one that may be unfinished stays hidden.
    fn spend(&mut self, text: &str, waits: bool) {
        let mut lines = Lines::default();
        while self.shown < text.len() {
            let Some((end, cost)) = next(text, self.shown, waits, &mut lines) else {
                self.credit = 0.0;
                return;
            };
            if self.credit < cost as f64 {
                return;
            }
            self.credit -= cost as f64;
            self.shown = end;
        }
    }
}

/// Whether an answer that starts as `text` came all at once.
fn came_whole(text: &str) -> bool {
    let text = text.trim_end();
    text.len() >= WHOLE_BYTES
        || text
            .lines()
            .filter(|line| line.trim().is_empty())
            .nth(WHOLE_BREAKS - 1)
            .is_some()
}

/// The next place after `from` where `text` can stop, and how many bytes a
/// reader sees come: after a whole word, and never where a mark would
/// stand alone or a table show as its characters. None while that takes
/// text that hasn't come.
fn next(text: &str, from: usize, waits: bool, lines: &mut Lines) -> Option<(usize, usize)> {
    let mut end = from;
    let mut cost = 0;
    while end < text.len() {
        let (word, letters) = word(&text[end..]);
        end += word;
        cost += letters;
        if end == text.len() {
            break;
        }
        lines.go_to(text, end);
        if lines.may_stop(text, end, waits) {
            return Some((end, cost));
        }
    }
    // The last word may still grow.
    (!waits).then_some((text.len(), cost))
}

/// A space that words part at. The others keep two words together.
fn parts(character: char) -> bool {
    character.is_whitespace() && !matches!(character, '\u{a0}' | '\u{202f}' | '\u{2007}')
}

/// Whether `character` is of a script that writes no spaces between words:
/// Thai, Lao, Burmese, Khmer, Chinese and Japanese.
fn unspaced(character: char) -> bool {
    matches!(
        u32::from(character),
        0x0e00..=0x0eff
            | 0x1000..=0x109f
            | 0x1780..=0x17ff
            | 0x2e80..=0x9fff
            | 0xf900..=0xfaff
            | 0xff00..=0xffef
            | 0x2_0000..=0x3_ffff
    )
}

/// How long the first word of `text` is with the spaces before it, and how
/// many bytes of it a reader sees. A link's address comes with its words
/// and counts for nothing.
fn word(text: &str) -> (usize, usize) {
    let start = text.len() - text.trim_start_matches(parts).len();
    let text = &text[start..];
    let plain = text.find(parts).unwrap_or(text.len());
    let plain = text[..plain].find("](").unwrap_or(plain);
    let long = text[..plain].chars().nth(LONG_WORD).is_some();
    let mut seen = 0;
    let mut address = 0;
    let mut flows = false;
    for (at, cluster) in text.grapheme_indices(true) {
        if at < address {
            continue;
        }
        let first = cluster.chars().next().unwrap_or(' ');
        if parts(first) {
            return (start + at, seen);
        }
        if text[at..].starts_with("](") {
            match address_len(&text[at..]) {
                Some(length) => {
                    address = at + length;
                    flows = false;
                    continue;
                }
                None if at > 0 => return (start + at, seen),
                None => {}
            }
        }
        let alone = unspaced(first) || (long && at < plain);
        if at > 0 && at != address && (alone || flows) {
            return (start + at, seen);
        }
        flows = alone;
        seen += cluster.len();
    }
    (start + text.len(), seen)
}

/// How long the address of a link is, from the `](` that `text` starts
/// with to its last parenthesis, if that came.
fn address_len(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, character) in text.char_indices() {
        match character {
            '\n' => return None,
            '(' => depth += 1,
            ')' if depth == 1 => return Some(at + 1),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// What the lines before a place in a text say about it.
#[derive(Default)]
struct Lines {
    /// Where the line that holds the place starts.
    line: usize,
    /// The code block it's in.
    fence: Option<Fence>,
    /// It's in a table's rows, or in the line of dashes under its header.
    table: bool,
    dashes: bool,
}

impl Lines {
    /// Read on to `at`, further in `text`.
    fn go_to(&mut self, text: &str, at: usize) {
        while let Some(end) = text[self.line..at].find('\n') {
            let line = &text[self.line..self.line + end];
            self.table &= !line.trim().is_empty() && !starts_block(line);
            let held = self.fence.as_ref().is_some_and(|fence| fence.holds(line));
            self.fence = fence_after(self.fence.take(), line);
            if held || self.fence.is_some() {
                // Code, or the marks around it.
            } else if self.dashes {
                (self.dashes, self.table) = (false, true);
            } else if !self.table {
                self.dashes = heads_table(&text[self.line..]) == Some(true);
            }
            self.line += end + 1;
        }
    }

    /// Whether the text looks right when it stops at `end`, in the line
    /// this read on to. `waits` says that more is coming.
    fn may_stop(&self, text: &str, end: usize, waits: bool) -> bool {
        let line = &text[self.line..end];
        if self.fence.as_ref().is_some_and(|fence| fence.holds(line)) {
            return true;
        }
        let ends_line = text[end..]
            .trim_start_matches([' ', '\t', '\r'])
            .starts_with('\n');
        if self.dashes {
            return ends_line;
        }
        if self.table && !starts_block(line) {
            let row = line.trim_end();
            let cell = row.ends_with('|') && !row.ends_with("\\|");
            return ends_line || (cell && !row.trim_matches(['|', ' ', '\t', '>']).is_empty());
        }
        if opens_fence(line).is_some() || bare(line) {
            return false;
        }
        match heads_table(&text[self.line..]) {
            Some(heads) => !heads,
            None => !waits,
        }
    }
}

/// `line` without the marks of the quotes it's in.
fn unquoted(line: &str) -> &str {
    line.trim_start_matches(['>', ' ', '\t'])
}

/// A code block that is open.
struct Fence {
    /// The marks that opened it, and how many.
    mark: char,
    count: usize,
    /// The quotes and list items that opened in the same line, outermost
    /// first. The block ends where one of them does.
    inside: Vec<Inside>,
}

#[derive(Clone, Copy)]
enum Inside {
    Quote,
    /// A list item, and how many columns in its text starts.
    Item(usize),
}

impl Fence {
    /// What `line` holds within the quotes and list items the block is in,
    /// or none when it's no longer in them.
    fn within<'a>(&self, line: &'a str) -> Option<&'a str> {
        let mut rest = line;
        let mut column = 0;
        for inside in &self.inside {
            let most = match inside {
                Inside::Quote => usize::MAX,
                Inside::Item(width) => *width,
            };
            let (text, width) = unindented(rest, column, most);
            column += width;
            rest = match inside {
                Inside::Quote => {
                    column += 1;
                    text.strip_prefix('>')?
                }
                // An item goes on after an empty line.
                Inside::Item(_) if text.trim().is_empty() => "",
                Inside::Item(most) => (width >= *most).then_some(text)?,
            };
        }
        Some(rest)
    }

    fn holds(&self, line: &str) -> bool {
        self.within(line).is_some()
    }
}

/// `text` without the spaces and tabs it starts with, up to `most` columns
/// of them, and how many columns those took. It starts at `column`.
fn unindented(text: &str, column: usize, most: usize) -> (&str, usize) {
    let mut width = 0;
    for (at, character) in text.char_indices() {
        let next = match character {
            ' ' => 1,
            '\t' => 4 - (column + width) % 4,
            _ => 0,
        };
        if next == 0 || width >= most {
            return (&text[at..], width);
        }
        width += next;
    }
    ("", width)
}

/// The quotes and list items that open in `line`, and what follows their
/// marks.
fn opened(line: &str) -> (Vec<Inside>, &str) {
    let mut inside = Vec::new();
    let mut column = 0;
    let mut rest = line;
    loop {
        let (text, lead) = unindented(rest, column, usize::MAX);
        if let Some(after) = text.strip_prefix('>') {
            inside.push(Inside::Quote);
            column += lead + 1;
            rest = after;
            continue;
        }
        let word = text.split([' ', '\t']).next().unwrap_or_default();
        let after = &text[word.len()..];
        if !marks_item(word) || after.is_empty() {
            return (inside, text);
        }
        let start = lead + word.len();
        let (after, gap) = unindented(after, column + start, usize::MAX);
        inside.push(Inside::Item(start + gap));
        column += start + gap;
        rest = after;
    }
}

/// The code block that `line` opens, also after the marks of quotes and
/// list items.
fn opens_fence(line: &str) -> Option<Fence> {
    let (inside, text) = opened(line);
    let mark = text
        .chars()
        .next()
        .filter(|mark| matches!(mark, '`' | '~'))?;
    let count = text.chars().take_while(|next| *next == mark).count();
    // Three backticks around words on one line are code in a sentence.
    let block = count >= 3 && !(mark == '`' && text[count..].contains('`'));
    block.then_some(Fence {
        mark,
        count,
        inside,
    })
}

/// The code block that is open after `line`, when `open` was before it.
fn fence_after(open: Option<Fence>, line: &str) -> Option<Fence> {
    let Some(fence) = open else {
        return opens_fence(line);
    };
    let Some(text) = fence.within(line) else {
        // The quote or list item ended, and the code with it.
        return opens_fence(line);
    };
    let marks = text.trim();
    let closes = marks.len() >= fence.count && marks.chars().all(|next| next == fence.mark);
    (!closes).then_some(fence)
}

/// Whether `word` starts a list item.
fn marks_item(word: &str) -> bool {
    let number = word.strip_suffix(['.', ')']).unwrap_or_default();
    matches!(word, "-" | "*" | "+")
        || ((1..=9).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Whether `word` starts a list item or a heading.
fn marks_block(word: &str) -> bool {
    marks_item(word)
        || (word.len() <= 6 && !word.is_empty() && word.bytes().all(|byte| byte == b'#'))
}

/// Whether `line` can't go on a table: it starts a block of its own.
fn starts_block(line: &str) -> bool {
    let word = line.split_whitespace().next().unwrap_or_default();
    marks_block(word) || opens_fence(line).is_some()
}

/// Whether `line` is only marks, with nothing yet that they mark.
fn bare(line: &str) -> bool {
    let mut rest = unquoted(line).trim_end();
    loop {
        let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        if !marks_block(word) {
            break;
        }
        rest = unquoted(after);
    }
    for task in ["[ ]", "[x]", "[X]"] {
        rest = rest.strip_prefix(task).unwrap_or(rest);
    }
    rest.chars()
        .all(|mark| matches!(mark, '*' | '_' | '~' | '`' | '[' | '!') || mark.is_whitespace())
}

/// Whether the first line of `text` heads a table, which the dashes under
/// it say. None while they may still come.
fn heads_table(text: &str) -> Option<bool> {
    let Some((head, after)) = text.split_once('\n') else {
        return if unquoted(text).starts_with('|') {
            None
        } else {
            Some(false)
        };
    };
    if !head.contains('|') {
        return Some(false);
    }
    let (dashes, whole) = match after.split_once('\n') {
        Some((dashes, _)) => (dashes, true),
        None => (after, false),
    };
    let like_dashes = |mark: char| matches!(mark, '|' | ':' | '-' | '>') || mark.is_whitespace();
    if !dashes.chars().all(like_dashes) {
        return Some(false);
    }
    whole.then(|| {
        let marks = cells(dashes).all(|cell| {
            let cell = cell.trim();
            let cell = cell.strip_prefix(':').unwrap_or(cell);
            let cell = cell.strip_suffix(':').unwrap_or(cell);
            !cell.is_empty() && cell.chars().all(|mark| mark == '-')
        });
        marks && cells(head).count() == cells(dashes).count()
    })
}

/// The cells of the table row `line`.
fn cells(line: &str) -> impl Iterator<Item = &str> {
    let row = unquoted(line).trim_end();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = match row.strip_suffix('|') {
        Some(cut) if !cut.ends_with('\\') => cut,
        _ => row,
    };
    let mut escaped = false;
    row.split(move |mark| {
        let splits = mark == '|' && !escaped;
        escaped = mark == '\\' && !escaped;
        splits
    })
}

/// `text`, the start of an answer, with the emphasis, code or link its
/// last line leaves open closed, so its marks never flash as characters.
pub(super) fn closed(text: &str) -> Cow<'_, str> {
    if text.lines().fold(None, fence_after).is_some() {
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
        if !in_code && let Some(inside) = rest.strip_prefix("[[") {
            match inside.find("]]") {
                Some(end) => {
                    at += end + 4;
                    continue;
                }
                // The file's name, or the words after a bar, so far.
                None if !inside.contains('[') => {
                    link = Some(at);
                    break;
                }
                None => {}
            }
        }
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
                // Brackets with no address after them are just brackets.
                ']' if !rest.starts_with("](") => link = None,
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
            // Nor does a star before the end of something, as in `count(*)`
            // and `*.md`.
            None if mark == "*" && after.is_some_and(|after| ")],.;:!?/".contains(after)) => {}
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
        let label = match label.strip_prefix('[') {
            Some(file) => file.rsplit('|').next().unwrap_or(file),
            None => label.split("](").next().unwrap_or(label),
        };
        let label = label.strip_suffix(']').unwrap_or(label).to_owned();
        shown.truncate(link);
        if shown.ends_with('!') {
            // An image, which shows as its description.
            shown.pop();
        }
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
            ("TODO [optional]", ""),
            ("TODO [optional] and more", ""),
            ("Use count(*)", ""),
            ("Every *.md file", ""),
            ("See ![a be", "See a be"),
            ("I made [[Pack", "I made Pack"),
            ("I made [[Packing List]", "I made Packing List"),
            ("I made [[Notes/Soup|the so", "I made the so"),
            ("I made [[Packing List]] for", ""),
            ("Use `[[Pack", "Use `[[Pack`"),
            ("~~~\nlet a = **b", ""),
        ] {
            let wanted = if shown.is_empty() { half } else { shown };
            assert_eq!(closed(half), wanted, "{half}");
        }
    }

    /// Code blocks that start in a list item or a quote, whole, and then one
    /// each whose item or quote ends before its closing marks.
    const NESTED: &[&str] = &[
        "- ```rust\n  let a = 1;\n  ```\n",
        "* ~~~\n  # x\n  ```\n  ~~~\n",
        "- Beds\n  - ```sh\n    make **all\n    ```\n",
        "- - + ```\n      a | b\n      ```\n",
        "1. ```rust\n   let a = 1;\n\n   let b = 2;\n   ```\n",
        "12) ````\n    ```\n    ````\n",
        "1. One\n   - ```\n     - | x\n     ```\n2. Two\n",
        "> ```rust\n> let a = 1;\n> ```\n",
        "> - ```\n>   > x\n>   ```\n",
        "- > ```\n  > ``\n  > ```\n",
        "> > 1. ```\n> >    x\n> >    ```\n",
        "-\t```\n\tx\n\t```\n",
        "- ```rust\n  let a = 1;\n- Two\n",
        "- ```rust\n  let a = 1;\n\nAfter\n",
        "> ```\n> x\n\nAfter\n",
        "> ```\n> x\n- ```\n  y\n  ```\n",
        "```\n- ```\n> ```\n```\n",
    ];

    #[test]
    fn a_code_block_in_a_list_or_a_quote_ends_where_it_does_on_the_page() {
        for text in NESTED {
            // What the Markdown parser takes as code, line by line.
            let arena = comrak::Arena::new();
            let root = comrak::parse_document(&arena, text, &comrak::Options::default());
            let mut code = Vec::new();
            for node in root.descendants() {
                let node = node.data();
                if let comrak::nodes::NodeValue::CodeBlock(block) = &node.value {
                    code.push((node.sourcepos.start.line, block.literal.lines().count()));
                }
            }
            let mut open = None;
            for (index, line) in text.lines().enumerate() {
                let number = index + 1;
                let held = code
                    .iter()
                    .any(|(start, lines)| (start + 1..=start + lines).contains(&number));
                open = fence_after(open, line);
                let opens = code.iter().any(|(start, _)| *start == number);
                let blank = line.trim().is_empty();
                assert!(
                    blank || open.is_some() == (held || opens),
                    "{line} in {text}"
                );
            }
        }
    }

    #[test]
    fn text_after_a_code_block_in_a_list_or_a_quote_shows_no_marks() {
        for text in NESTED {
            let half = format!("{text}\nUse **warm");
            assert_eq!(closed(&half), format!("{half}**"), "{text}");
            // A table that follows never shows as its characters.
            let table = "\n| Plant | Pot |\n| --- | --- |\n| Thyme | 15 cm |\n\nDone now.";
            let whole = format!("{text}{table}");
            let mut stream = Stream::new("", true, 0.0);
            let mut time = 0.0;
            for (end, _) in whole.char_indices() {
                for _ in 0..3 {
                    let shown = stream.follow(&whole[..end], true, time);
                    time += 1.0 / 60.0;
                    let rows = whole[..shown].get(text.len()..).unwrap_or_default();
                    assert!(
                        rows.trim().is_empty() || rows.contains("| --- | --- |"),
                        "a raw table: {rows}"
                    );
                }
            }
        }
    }

    /// Text in many scripts, with the characters that take several bytes or
    /// join others, and each kind of block.
    const SAMPLES: &[&str] = &[
        "Il a dit : «\u{a0}bonjour à tous\u{a0}»\u{a0}: ça va\u{202f}? Oui\u{202f}! Très bien.",
        "«\u{a0}mot suite»",
        "mot\u{202f}!",
        "水\u{3000}水",
        "春に\u{3000}トマトを植えます。霜が終わってから、苗を庭に出してください。",
        "春天种植番茄之前请先检查土壤温度然后再浇水并且施肥",
        "A family \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} and \u{1f44d}\u{1f3fd} and \u{1f1eb}\u{1f1f7}.",
        "e\u{301}te\u{301} a\u{308}\u{301}\u{323} fin",
        "ازرع الطماطم بعد آخر صقيع، ثم اسقها في الصباح.",
        "ปลูกมะเขือเทศหลังน้ำค้างแข็งครั้งสุดท้าย",
        "토마토는 마지막 서리가 지난 후에 심으세요.",
        "a\tb\t\tc",
        "one\r\ntwo\r\n\r\n- three\r\n",
        "   \u{a0} \n  ",
        "",
        "See https://example.com/a/very/long/address/that/goes/on?and=on&for=ever#here now",
        "See [the guide](https://en.wikipedia.org/wiki/Basil_(herb)) and ![a bed](bed.png), then [x",
        "# Plan\n\n- **Tomatoes** in `pots`\n- [ ] Basil\n\n1. One\n2) Two\n\n> - Quote\n\n---\n\nEnd",
        "Pots:\n\n| Plant | Pot |\n|---|:-:|\n| Thyme | 15 cm |\n| a \\| b | 水 |\nafter\n\ndone",
        "| not a table\nafter all | it is not\n\n```rust\n- | let a = 1;\n```\n\n~~~\n# x\n~~~\nEnd",
        "a | b\n--|--\n1 | 2\n# Done\n\\",
        "*** ___ ~~ ** * ` [ ]( ](a [a]( ) `` ~~~",
    ];

    /// Check that `stream` shows `text` up to a place it can stop, no
    /// earlier than `last`, and that drawing it panics nowhere.
    fn check(stream: &mut Stream, text: &str, (live, time): (bool, f64), last: usize) -> usize {
        let shown = stream.follow(text, live, time);
        assert!(text.is_char_boundary(shown), "{shown} in {text:?}");
        assert!(shown >= last, "{shown} after {last} in {text:?}");
        assert_eq!(stream.behind(), shown < text.len());
        // The same moment again changes nothing.
        let drawn = stream.draw(text, live, time);
        if !stream.grows(time) {
            assert_eq!(drawn, text);
        }
        shown
    }

    /// Follow `text`, all of it there, from `time` on until it shows.
    /// Returns how long that takes.
    fn finish(stream: &mut Stream, text: &str, live: bool, time: f64) -> f64 {
        let mut last = 0;
        for frame in 0..600 {
            let since = f64::from(frame) / 120.0;
            last = check(stream, text, (live, time + since), last);
            if last == text.len() {
                return since;
            }
        }
        panic!("{:?} never shows of {text:?}", &text[last..]);
    }

    #[test]
    fn any_text_shows_whole_at_any_pace() {
        for sample in SAMPLES {
            for step in [0.0, 0.004, 1.0 / 60.0, 0.05, 0.3, 0.8, 3.0] {
                let mut stream = Stream::new("", true, 10.0);
                let (mut time, mut last) = (10.0, 0);
                for (at, character) in sample.char_indices() {
                    let text = &sample[..at + character.len_utf8()];
                    last = check(&mut stream, text, (true, time), last);
                    time += step;
                }
                let mut ended = stream.clone();
                assert!(finish(&mut stream, sample, true, time) < 1.0);
                assert!(finish(&mut ended, sample, false, time) <= 0.5);
            }
        }
    }

    /// Numbers that look random and are the same every time.
    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % sides as u64) as usize
        }
    }

    #[test]
    fn random_text_in_every_script_never_breaks_and_never_loses_a_word() {
        let mut letters: Vec<char> = SAMPLES.iter().flat_map(|sample| sample.chars()).collect();
        letters.extend("    \n\n\n||--**``[](>#1.)\\~_!\u{200d}\u{fe0f}\u{301}\0".chars());
        let ctx = egui::Context::default();
        let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
        for round in 0..1500 {
            let length = dice.roll(160);
            let text: String = (0..length)
                .map(|_| letters[dice.roll(letters.len())])
                .collect();
            let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
            let mut stream = Stream::new("", true, 0.0);
            let (mut time, mut came, mut last) = (0.0, 0, 0);
            while came < ends.len() {
                time += [0.0, 0.008, 0.016, 0.1, 0.5, 1.5][dice.roll(6)];
                came = (came + dice.roll(12)).min(ends.len());
                let so_far = &text[..ends.get(came).copied().unwrap_or(text.len())];
                last = check(&mut stream, so_far, (dice.roll(20) > 0, time), last);
            }
            finish(&mut stream, &text, dice.roll(2) == 0, time);
            // Every place it could stop draws.
            if round % 50 == 0 {
                for end in &ends {
                    let half = closed(&text[..*end]).into_owned();
                    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                        crate::markdown::show(ui, &half);
                    });
                    output.textures_delta.clear();
                }
            }
        }
    }

    #[test]
    fn text_that_another_replaces_shows_whole() {
        let texts = [
            "abcdef ghi jkl",
            "aé水😀 b",
            "水水水水水",
            "a",
            "",
            "A new one entirely, and longer.",
        ];
        for old in texts {
            for new in texts {
                for frames in 0..30 {
                    let mut stream = Stream::new("", true, 0.0);
                    let mut time = 0.0;
                    for _ in 0..frames {
                        stream.follow(old, true, time);
                        time += 0.03;
                    }
                    finish(&mut stream, new, frames % 2 == 0, time);
                }
            }
        }
    }

    #[test]
    fn a_pause_in_the_middle_of_anything_shows_what_came() {
        for text in [
            "Some words and hal",
            "One item:\n\n- ",
            "Pots:\n\n| Plant | Po",
            "Pots:\n\n| Plant | Pot |\n|---|--",
            "Pots:\n\n| Plant | Pot |\n|---|---|\n| Thy",
            "Code:\n\n```ru",
            "## ",
            "水水",
        ] {
            let mut stream = Stream::new("So", true, 0.0);
            assert!(finish(&mut stream, text, true, 0.1) <= 1.0, "{text}");
            assert!(!stream.grows(1.2), "{text} comes to rest");
            assert_eq!(stream.draw(text, true, 1.2), text);
            assert!(stream.grew());
        }
    }

    #[test]
    fn a_slow_model_that_stops_holds_nothing_back() {
        // A few letters every 0.65 seconds, then no more.
        let start = "The soil is warm in May";
        let mut stream = Stream::new("", true, 0.0);
        let mut time = 0.0;
        for end in (3..start.len()).step_by(3) {
            for _ in 0..78 {
                stream.follow(&start[..end], true, time);
                time += 1.0 / 120.0;
            }
        }
        let mut long = stream.clone();
        assert!(finish(&mut stream, start, true, time) < 1.0);
        assert!(!stream.grows(time + 1.0), "it comes to rest");
        // A long piece comes, and the run ends.
        let text = format!("{start}{}", ", so plant".repeat(40));
        long.follow(&text, true, time);
        assert!(long.behind());
        assert!(finish(&mut long, &text, false, time) <= 0.5);
    }

    #[test]
    fn brackets_and_stars_show_as_written_once_the_text_pauses() {
        for text in ["TODO [optional]", "Use count(*)", "Then **half", "2 *3"] {
            let mut stream = Stream::new("So", true, 0.0);
            for frame in 0..120 {
                stream.follow(text, true, 0.1 + f64::from(frame) / 120.0);
            }
            assert_eq!(stream.draw(text, true, 1.1), text);
        }
        // The brackets never go while words follow.
        let text = "TODO [optional] and more words";
        let mut stream = Stream::new("So", true, 0.0);
        for frame in 0..60 {
            let drawn = stream.draw(text, true, f64::from(frame) / 60.0);
            assert!(text.starts_with(&*drawn), "{drawn}");
        }
        // A link's address stays hidden while it comes.
        let text = "See [the guide](https://example.com/a/long/way/to/the/page";
        let mut stream = Stream::new("See", true, 0.0);
        let mut drawn = String::new();
        for end in 4..text.len() {
            let time = end as f64 * 0.03;
            drawn = stream.draw(&text[..end], true, time).into_owned();
            assert!("See the guide".starts_with(&*drawn), "{drawn}");
        }
        assert_eq!(drawn, "See the guide");
    }

    #[test]
    fn a_strange_clock_loses_nothing() {
        let text = "Plant them after the last frost, then water them.";
        let mut stream = Stream::new("Plant them", true, 100.0);
        let mut last = 0;
        for time in [100.0, 100.0, 100.1, 100.05, 100.05, 100.2, 99.9, 100.3] {
            last = check(&mut stream, text, (true, time), last);
        }
        assert!(last < text.len());
        // A minute later all of it shows at once.
        assert_eq!(stream.follow(text, true, 160.0), text.len());
        // A clock that starts over holds nothing back.
        let mut stream = Stream::new("Plant them", true, 100.0);
        stream.follow(text, true, 100.1);
        assert!(finish(&mut stream, text, true, 0.0) < 1.0);
    }

    #[test]
    fn what_was_there_or_came_whole_shows_at_once() {
        let long = "One.\n\nTwo.\n\nThree is half wri";
        assert_eq!(
            Stream::new("Half a wo", false, 5.0).follow("Half a wo", true, 5.0),
            9
        );
        assert_eq!(
            Stream::new(long, true, 5.0).follow(long, true, 5.0),
            long.len()
        );
        let mut empty = Stream::new("", true, 5.0);
        assert_eq!(empty.follow(long, true, 5.1), long.len());
        // One that was there asks for nothing until it grows.
        let mut stream = Stream::new("Half a wo", false, 5.0);
        stream.follow("Half a wo", true, 5.0);
        assert!(!stream.behind() && !stream.grew() && !stream.grows(5.0));
        assert!(stream.follow("Half a word more", true, 5.1) < 16);
        assert!(stream.grew() && stream.grows(5.1));
    }

    #[test]
    fn whole_words_and_blocks_show() {
        let text = "Here is a plan:\n\n- **Warm** spot\n- [ ] A task\n\n1. First\n2. Second\n\n\
                    > Water well.\n\n## Next steps\n\n| Plant | Pot |\n| --- | --- |\n\
                    | Thyme | 15 cm |\n| Basil | 20 cm |\n\n```sh\nmake all\n```\n\n\
                    - ```sh\n  make one\n  ```\n\nDone now.";
        for size in [1, 3, 7, 20] {
            let mut stream = Stream::new("", true, 0.0);
            let mut stops = Vec::new();
            let mut time = 0.0;
            for end in (size..text.len()).step_by(size) {
                for _ in 0..6 {
                    stops.push(stream.follow(&text[..end], true, time));
                    time += 1.0 / 60.0;
                }
            }
            stops.dedup();
            assert!(stops.len() > 20, "{stops:?}");
            for stop in stops {
                let (shown, rest) = text.split_at(stop);
                let line = shown.lines().next_back().unwrap_or_default();
                let next = rest.chars().next().unwrap();
                assert!(stop == 0 || next.is_whitespace(), "a cut word: {shown}");
                let marks = [
                    "-", "- [", "- [ ]", "1.", "2.", ">", "##", "```sh", "- ```", "- ```sh",
                ];
                assert!(!marks.contains(&line.trim()), "a mark alone: {shown}");
                if line.starts_with('|') {
                    assert!(shown.contains("| --- | --- |"), "a raw table: {shown}");
                }
            }
        }
    }

    /// How a text of 1,200 bytes looks when it comes in pieces of `size`
    /// bytes after each of `gaps`, in turn, at `rate` frames a second.
    /// Returns the longest time with nothing new and the longest a byte
    /// waits, in seconds, and the most bytes one frame shows. The first
    /// pieces, before it knows the pace, don't count.
    fn paced(size: usize, gaps: &[f64], rate: f64) -> (f64, f64, usize) {
        let text = "Water the young plants in the morning so they dry by night. ".repeat(20);
        let mut stream = Stream::new("", true, 0.0);
        let (mut came, mut due, mut pieces) = (0, 0.0, 0);
        let mut arrivals = Vec::new();
        let (mut last, mut changed) = (0, 0.0);
        let (mut still, mut late, mut most) = (0.0_f64, 0.0_f64, 0);
        let mut time = 0.0;
        while came < text.len() {
            while due <= time && came < text.len() {
                came = (came + size).min(text.len());
                arrivals.push((came, time));
                due += gaps[pieces % gaps.len()];
                pieces += 1;
            }
            let shown = stream.follow(&text[..came], true, time);
            if time > 1.5 {
                if let Some((_, since)) = arrivals.iter().find(|(end, _)| *end > shown) {
                    late = late.max(time - since);
                }
                most = most.max(shown - last);
                if shown > last {
                    still = still.max(time - changed);
                }
            }
            if shown > last {
                (last, changed) = (shown, time);
            }
            time += 1.0 / rate;
        }
        (still, late, most)
    }

    #[test]
    fn bursts_come_out_at_an_even_pace() {
        for rate in [60.0, 120.0] {
            for (size, gaps, longest) in [
                (60, &[0.3][..], 0.12),
                (120, &[0.6], 0.12),
                (30, &[0.1], 0.12),
                (4, &[0.016], 0.12),
                (60, &[0.1, 0.4, 0.2, 0.5], 0.2),
                // A slow model: each word waits for the next one.
                (6, &[0.25], 0.55),
            ] {
                let (still, late, most) = paced(size, gaps, rate);
                assert!(still <= longest, "{size} each {gaps:?}: {still} s still");
                assert!(late <= 1.0, "{size} each {gaps:?}: {late} s late");
                assert!(most <= 16, "{size} each {gaps:?}: {most} bytes at once");
            }
        }
    }
}
