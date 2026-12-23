//! What models thought before they answered or called a tool, to show in
//! the chat. It lives in memory only: no chat file holds it, and it goes
//! when Noura quits or opens another workspace. What a provider needs sent
//! back goes with the run instead, in [`super::history::Thoughts`].

use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

/// The most thoughts Noura remembers. The oldest go first.
const MOST: usize = 500;

/// The most bytes of one thought Noura keeps.
const LONGEST: usize = 256 * 1024;

/// What a model thought before one answer.
#[derive(Debug, Clone)]
pub(super) struct Thought {
    /// Markdown, as the model wrote it.
    pub text: String,
    /// When Noura asked for the answer.
    asked: Instant,
    /// How long the model thought, once its answer or a tool call came.
    pub took: Option<Duration>,
}

impl Thought {
    fn new(asked: Instant) -> Self {
        Self {
            text: String::new(),
            asked,
            took: None,
        }
    }

    /// Whether the model still thinks.
    pub fn live(&self) -> bool {
        self.took.is_none()
    }

    fn push(&mut self, delta: &str) {
        if self.text.len() + delta.len() > LONGEST {
            return;
        }
        // OpenAI sends a summary in parts that each open with a bold title,
        // and nothing separates a part from the sentence or title before.
        // When bold is open in that line, the marks close it instead.
        let line = self.text.rsplit('\n').next().unwrap_or_default();
        let ended = line.ends_with(['.', '!', '?', ':', ')', '*', '\u{2026}']);
        let closed = line.matches("**").count().is_multiple_of(2);
        if delta.starts_with("**") && ended && closed {
            self.text.push_str("\n\n");
        }
        self.text.push_str(delta);
    }
}

/// The thoughts of this session, by the ID of the assistant message each
/// came before.
#[derive(Debug, Default)]
pub(super) struct Thinking {
    thoughts: HashMap<String, Thought>,
    order: VecDeque<String>,
}

impl Thinking {
    /// More of what the model thinks before the answer `message`, which
    /// Noura asked for at `asked`.
    pub fn push(&mut self, message: &str, asked: Instant, delta: &str) {
        if !self.thoughts.contains_key(message) {
            if delta.trim().is_empty() {
                return;
            }
            self.order.push_back(message.to_owned());
            if self.order.len() > MOST
                && let Some(oldest) = self.order.pop_front()
            {
                self.thoughts.remove(&oldest);
            }
        }
        self.thoughts
            .entry(message.to_owned())
            .or_insert_with(|| Thought::new(asked))
            .push(delta);
    }

    /// The answer `message` began, called a tool or ended, so the model
    /// thinks no more.
    pub fn settle(&mut self, message: &str) {
        if let Some(thought) = self.thoughts.get_mut(message)
            && thought.took.is_none()
        {
            thought.took = Some(thought.asked.elapsed());
        }
    }

    pub fn get(&self, message: &str) -> Option<&Thought> {
        self.thoughts.get(message)
    }

    /// A copy of the thoughts before the messages `ids`.
    pub fn before<'a>(&self, ids: impl Iterator<Item = &'a str>) -> Self {
        let thoughts = ids
            .filter_map(|id| Some((id.to_owned(), self.thoughts.get(id)?.clone())))
            .collect();
        Self {
            thoughts,
            order: VecDeque::new(),
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The most characters of a heading the chat shows: about eight words, to
/// take in at a glance while the line it's in keeps changing.
const MOST_CHARS: usize = 48;

/// A bold line longer than this many characters is a sentence, not a title.
const LONGEST_BOLD: usize = 100;

/// What the thought `text` is about now, in a few words, such as `Checking
/// the dates`: the newest title a model gave a part of it. `live` says that
/// more of it may come.
///
/// Models that title their thoughts do it in one of three ways: a bold line,
/// a Markdown heading, or a numbered step that opens with a bold label and
/// a colon. Bold words anywhere else are about the subject, not about what
/// the model does. The newest title counts whatever its level, since it
/// says what happens now, and it stays until the next one is whole. One
/// still being written waits, so its words don't grow letter by letter.
///
/// A thought without titles has no heading. Its last sentence would change
/// too often to read, and seldom makes sense alone.
pub(super) fn heading(text: &str, live: bool) -> Option<String> {
    let mut newest = None;
    // The marks around the code it's in, where `#` starts a comment.
    let mut code: Option<&str> = None;
    let mut lines = text.split('\n').peekable();
    while let Some(line) = lines.next() {
        let whole = lines.peek().is_some() || !live;
        let line = line.trim_end();
        let start = line.trim_start();
        let marks = start.len() - start.trim_start_matches(['`', '~']).len();
        let (marks, rest) = start.split_at(marks);
        match code {
            Some(open) if rest.is_empty() && marks.starts_with(open) => code = None,
            Some(_) => {}
            None if marks.len() >= 3 && !rest.contains('`') => code = Some(marks),
            None => newest = title(line, whole).and_then(plain).or(newest),
        }
    }
    newest
}

/// The title that `line` is, or that it starts with. `whole` says that
/// nothing more comes in it.
fn title(line: &str, whole: bool) -> Option<&str> {
    let start = line.trim_start();
    // Further in, it belongs to the text of a step.
    if line.len() - start.len() > 3 {
        return None;
    }
    let words = start.trim_start_matches('#');
    if (1..=6).contains(&(start.len() - words.len())) {
        let spaced = words.starts_with([' ', '\t']);
        // Marks can close a heading too, after a space.
        let open = words.trim_end_matches('#');
        let words = if open.ends_with(' ') { open } else { words };
        return (whole && spaced).then_some(words);
    }
    let words = unnumbered(start);
    let numbered = words.len() < start.len();
    let (bold, after) = words.strip_prefix("**")?.split_once("**")?;
    if bold.trim() != bold || bold.is_empty() {
        return None;
    }
    // `***` is bold too.
    let after = after.trim_start_matches('*');
    if after.trim_start_matches(COLONS).is_empty() {
        return (whole && bold.chars().count() <= LONGEST_BOLD).then_some(bold);
    }
    let label = bold.ends_with(COLONS) || after.starts_with(COLONS);
    (numbered && label).then_some(bold)
}

/// `text` without the number of a step it starts with, such as `2.`.
fn unnumbered(text: &str) -> &str {
    let after = text.trim_start_matches(|letter: char| letter.is_ascii_digit());
    match after.strip_prefix(['.', ')']) {
        Some(step) if after.len() < text.len() && step.starts_with([' ', '\t']) => {
            step.trim_start()
        }
        _ => text,
    }
}

const COLONS: [char; 2] = [':', '\u{ff1a}'];

/// The words of `title` without marks, its number or the colon or period it
/// ends with, cut to [`MOST_CHARS`]. None when no word is left.
fn plain(title: &str) -> Option<String> {
    let words: String = title
        .chars()
        .filter(|letter| !matches!(letter, '*' | '`') && !letter.is_control())
        // In the chat's line, this dot parts one thing from the next.
        .map(|letter| if letter == '\u{b7}' { ' ' } else { letter })
        .collect();
    let ends = |letter: char| letter.is_whitespace() || ":.\u{ff1a}\u{3002}".contains(letter);
    let mut words = unnumbered(words.trim()).trim_end_matches(ends);
    if words.chars().count() > MOST_CHARS {
        // An aside says the least.
        words = words
            .split_once(" (")
            .map_or(words, |(before, _)| before)
            .trim_end();
    }
    words
        .contains(char::is_alphanumeric)
        .then(|| super::copy::short_title(words, MOST_CHARS))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The heading of a thought that goes on, and of one that ended.
    fn both(text: &str) -> (Option<String>, Option<String>) {
        (heading(text, true), heading(text, false))
    }

    /// Check that `text` shows `title`, whether the thought goes on or not.
    #[track_caller]
    fn shows<'a>(text: &str, title: impl Into<Option<&'a str>>) {
        let title = title.into().map(str::to_owned);
        assert_eq!(both(text), (title.clone(), title), "{text}");
    }

    #[test]
    fn each_provider_s_way_to_name_a_step_shows() {
        // A summary by OpenAI, and one by Gemini.
        shows(
            "**Responding to a greeting**\n\nThe user just said, \"Hello!\" So",
            "Responding to a greeting",
        );
        shows(
            "**Evaluating the clues**\n\nI'm considering...",
            "Evaluating the clues",
        );
        // Qwen numbers its steps, and goes on in the same line or under it.
        shows(
            "Thinking Process:\n\n1.  **Analyze the Request:** The user wants 15% of 240.\n\n\
             2.  **Identify the Core Operation:** The problem",
            "Identify the Core Operation",
        );
        shows(
            "1.  **Analyze the Request:**\n    *   Input: \"hello world\"\n    *   **Intent:** a greeting",
            "Analyze the Request",
        );
        // Headings, and steps that carry their number in the title.
        shows("### 2. Work out `x`\n\nSo x", "Work out x");
        shows("**3) Check the result**\nIt", "Check the result");
        shows("## Plan ##\n", "Plan");
        shows("# The C# client\n", "The C# client");
    }

    #[test]
    fn plain_thoughts_have_no_heading() {
        for text in [
            "",
            "\n\n",
            "I should check the dates.\nFrost ends in May.\n",
            // Bold words in a sentence, and what a list is about.
            "The **frost** date\nmatters.\n",
            "**Frost** ends in May.\n",
            "**One** and **two**\n",
            "- **Tomatoes:** after the frost\n* **Basil**\n",
            "1. **Tomatoes** need sun\n",
            "1. Plant\n2. Water\n",
            "    **Intent**\n",
            // Not Markdown for a heading, or nothing in it.
            "#garden\n#1\n####### Seven\n",
            "** Plan **\n",
            "**\n***\n****\n** **\n**`**\n**:**\n#\n## ##\n",
            "__init__\n",
        ] {
            shows(text, None);
        }
        // Bold from end to end, but a sentence.
        let sentence = format!(
            "**So the answer is {}**\n",
            "that you wait a week ".repeat(5)
        );
        shows(&sentence, None);
    }

    #[test]
    fn the_newest_heading_shows_until_the_next_is_whole() {
        let start = "**Reading the plan**\n\nIt lists beds.\n\n";
        let next = "**Picking the seeds**\n\nTomatoes";
        let mut seen = Vec::new();
        for (end, _) in next.char_indices() {
            seen.extend(heading(&format!("{start}{}", &next[..end]), true));
        }
        seen.dedup();
        assert_eq!(seen, ["Reading the plan", "Picking the seeds"]);
        // Its level says nothing about what comes now.
        shows("### Beds\n\n# Seeds\n\n### Pots\n\nBig", "Pots");
        // One with no words hides nothing.
        shows(&format!("{start}****\n\n** **\n"), "Reading the plan");
    }

    #[test]
    fn a_heading_still_being_written_waits() {
        for half in ["**Checking the da", "# Checking the da", "1. **Checking:*"] {
            assert_eq!(both(half).0, None, "{half}");
        }
        // More can follow in its line, which would make it a sentence.
        assert_eq!(both("**Checking the dates**").0, None);
        assert_eq!(both("**Checking the dates** is next.\n"), (None, None));
        // Nothing follows once the thought ended.
        for whole in ["**Checking the dates**", "# Checking the dates"] {
            assert_eq!(both(whole).1.as_deref(), Some("Checking the dates"));
        }
        // One cut off in the middle never shows.
        assert_eq!(both("**Checking the da").1, None);
    }

    #[test]
    fn a_long_heading_keeps_to_a_few_words() {
        shows(
            "**My Thought Process for Solving the Quadratic Equation**\n",
            "My Thought Process for Solving the Quadratic\u{2026}",
        );
        // An aside goes first.
        shows(
            "6.  **Draft the Explanation (Method 3: Breaking it down - often easier):**\n",
            "Draft the Explanation",
        );
        shows("**Draft (short)**\n", "Draft (short)");
        let long = format!("# {}\n", "霜".repeat(80));
        let shown = heading(&long, true).unwrap();
        assert_eq!(shown.chars().count(), MOST_CHARS);
    }

    #[test]
    fn code_in_a_thought_has_no_headings() {
        let start = "**Writing the script**\n\n";
        for code in [
            "```sh\n# Install it\nmake\n",
            "```python\n# Load\n```\nThen it runs.\n",
            "~~~\n```\n# Load\n",
            "  ````\n```\n# Load\n````\n",
        ] {
            shows(&format!("{start}{code}"), "Writing the script");
        }
        shows("```\n# Load\n```\n\n## Testing it\n", "Testing it");
        shows("```inline```\n## Testing it\n", "Testing it");
    }

    #[test]
    fn a_heading_reads_as_plain_words_in_any_language() {
        for (line, title) in [
            ("**霜の日を確認する**", "霜の日を確認する"),
            ("**1. 分析请求：**", "分析请求"),
            ("**Vérifier les dates\u{a0}:**", "Vérifier les dates"),
            ("**Vérifier\u{a0}: les dates**", "Vérifier : les dates"),
            ("***Checking the dates***", "Checking the dates"),
            ("### **Checking the dates**", "Checking the dates"),
            ("**Checking the dates**:", "Checking the dates"),
            ("**Checking the dates.** \r", "Checking the dates"),
            // A dot between words would read as two things.
            ("**Beds \u{b7} dates**", "Beds dates"),
        ] {
            shows(&format!("{line}\n"), title);
        }
    }

    #[test]
    fn a_summary_s_parts_stay_apart() {
        let mut thinking = Thinking::default();
        let asked = Instant::now();
        // Also after a part that is only its title.
        for delta in [
            "**Reading**\n\nIt lists beds.",
            "**Picking",
            " seeds**",
            "**",
            "Pots**",
        ] {
            thinking.push("m", asked, delta);
        }
        assert_eq!(
            thinking.get("m").unwrap().text,
            "**Reading**\n\nIt lists beds.\n\n**Picking seeds**\n\n**Pots**"
        );
        // The marks that close a title aren't a new part.
        for delta in ["**Is it warm?", "**\n\nIn", " the **sun", "**", " yes"] {
            thinking.push("n", asked, delta);
        }
        assert_eq!(
            thinking.get("n").unwrap().text,
            "**Is it warm?**\n\nIn the **sun** yes"
        );
    }

    #[test]
    fn a_thought_with_no_words_never_shows() {
        let mut thinking = Thinking::default();
        thinking.push("m", Instant::now(), "\n");
        assert!(thinking.get("m").is_none());
        thinking.settle("m");
        assert!(thinking.get("m").is_none());
    }

    #[test]
    fn the_oldest_thoughts_go_first() {
        let mut thinking = Thinking::default();
        for index in 0..=MOST {
            thinking.push(&format!("m{index}"), Instant::now(), "So");
        }
        assert!(thinking.get("m0").is_none());
        assert!(thinking.get("m1").is_some());
        assert_eq!(thinking.thoughts.len(), MOST);
        assert_eq!(thinking.order.len(), MOST);
    }
}
