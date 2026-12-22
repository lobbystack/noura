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
        // OpenAI sends a summary in parts that each open with a bold
        // heading, and nothing separates a part from the sentence before.
        if delta.starts_with("**") && self.text.ends_with(['.', '!', '?', ':', ')']) {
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

/// The last heading in `text`, such as `Checking the dates`: a line of
/// Markdown heading, or a line that is bold from end to end, as OpenAI
/// writes them. A heading still being written doesn't count, so the words
/// don't grow letter by letter.
pub(super) fn heading(text: &str) -> Option<String> {
    let whole = text.rfind('\n').map_or("", |end| &text[..end]);
    let last = &text[whole.len()..];
    // One pair of marks around the whole line, with no space inside them:
    // two pairs are two bold pieces, and spaced marks aren't bold at all.
    let bold = |line: &str| {
        let title = line.trim().strip_prefix("**")?.strip_suffix("**")?;
        let words = title.contains(|letter: char| {
            !letter.is_whitespace() && !letter.is_control() && !"*`#".contains(letter)
        });
        (words && title.trim() == title && !title.contains("**")).then(|| title.to_owned())
    };
    let titled = |line: &str| {
        let line = line.trim();
        let marks = line.len() - line.trim_start_matches('#').len();
        let title = line.get(marks..)?;
        ((1..=6).contains(&marks) && title.starts_with(' ')).then(|| title.to_owned())
    };
    let found = bold(last).or_else(|| {
        whole
            .lines()
            .rev()
            .find_map(|line| bold(line).or_else(|| titled(line)))
    })?;
    let plain: String = found
        .chars()
        .filter(|character| !matches!(character, '*' | '`' | '#') && !character.is_control())
        .collect();
    let plain = plain.trim();
    (!plain.is_empty()).then(|| super::copy::short_title(plain, 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_shows_once_it_is_whole() {
        assert_eq!(heading(""), None);
        assert_eq!(heading("I should check the dates."), None);
        assert_eq!(heading("**Checking the da"), None);
        assert_eq!(
            heading("**Checking the dates**").as_deref(),
            Some("Checking the dates")
        );
        assert_eq!(heading("# Checking the da"), None);
        assert_eq!(
            heading("# Checking the dates\nThe").as_deref(),
            Some("Checking the dates")
        );
        // A bold word in a sentence isn't a heading.
        assert_eq!(heading("The **frost** date\nmatters."), None);
        assert_eq!(heading("**One** and **two**"), None);
    }

    #[test]
    fn the_last_heading_wins() {
        let text = "**Reading the plan**\n\nIt lists beds.\n\n## Picking `seeds`\n\nTomatoes";
        assert_eq!(heading(text).as_deref(), Some("Picking seeds"));
    }

    #[test]
    fn a_heading_is_bold_from_end_to_end() {
        for empty in [
            "*",
            "**",
            "***",
            "****",
            "*****",
            "** **",
            "**`**",
            "**\u{a0}**",
        ] {
            assert_eq!(heading(empty), None, "{empty}");
            for end in ["", "\n"] {
                let text = format!("**Reading the plan**\n\n{empty}{end}");
                assert_eq!(
                    heading(&text).as_deref(),
                    Some("Reading the plan"),
                    "{text}"
                );
            }
        }
        for (line, title) in [
            ("**霜の日を確認する**", "霜の日を確認する"),
            ("**Vérifier\u{a0}: les dates**", "Vérifier : les dates"),
            (" \t **Checking the dates** \u{3000}", "Checking the dates"),
            ("***Checking the dates***", "Checking the dates"),
        ] {
            assert_eq!(heading(line).as_deref(), Some(title), "{line}");
        }
        assert_eq!(heading("**Checking** the **dates**"), None);
        assert_eq!(heading("** Checking the dates **"), None);
    }

    #[test]
    fn a_summary_s_parts_stay_apart() {
        let mut thinking = Thinking::default();
        let asked = Instant::now();
        for delta in ["**Reading**\n\nIt lists beds.", "**Picking", " seeds**"] {
            thinking.push("m", asked, delta);
        }
        assert_eq!(
            thinking.get("m").unwrap().text,
            "**Reading**\n\nIt lists beds.\n\n**Picking seeds**"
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
