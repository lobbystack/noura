//! Finding files by name, as search does when you type.
//!
//! A file matches when its name holds every typed word's letters in
//! order, or failing that, its path does, folders and extension included,
//! so "groceries.md" finds Groceries.md. An exact name comes first, then a
//! name that starts with what you typed, then a name and then a path that
//! holds each typed word as you typed it. Files that only have the letters
//! scattered come last. Within each group, `nucleo-matcher` ranks
//! consecutive letters and word starts higher, ignoring case and accents.

use std::cmp::{Ordering, Reverse};

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
};

use crate::files::{parent_of, sort_key, without_md};

/// One file search lists by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickOpenMatch {
    /// The name the file tree shows: Markdown files appear without `.md`.
    pub name: String,
    /// The folder that holds the file, or `""` at the top of the workspace.
    pub folder: String,
    pub relative_path: String,
}

/// Where a file's match ranks, best last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    /// The path, folders and extension included, holds the letters,
    /// scattered.
    ScatteredPath,
    /// The name holds the letters, scattered.
    ScatteredName,
    /// The path holds each typed word.
    Path,
    /// The name holds each typed word, or its initials.
    Name,
    /// The name starts with what you typed.
    Prefix,
    /// The name is what you typed.
    Exact,
}

/// How well a name or path matches what you typed: a better match is
/// greater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MatchScore {
    group: Group,
    score: u32,
}

impl MatchScore {
    /// Whether the match holds each typed word, rather than its letters
    /// scattered over other words.
    fn holds_words(self) -> bool {
        self.group >= Group::Path
    }
}

/// Scores names against what you typed, as search ranks file names.
pub(crate) struct NameScorer {
    pattern: Pattern,
    matcher: Matcher,
    /// What you typed, folded as [`sort_key`] folds names.
    folded: String,
    buffer: Vec<char>,
}

impl NameScorer {
    /// A scorer for `query`, or `None` when it holds nothing but spaces.
    pub(crate) fn new(query: &str) -> Option<Self> {
        let typed = query.split_whitespace().collect::<Vec<_>>().join(" ");
        if typed.is_empty() {
            return None;
        }
        Some(Self {
            folded: sort_key(&typed),
            pattern: Pattern::new(
                &typed,
                CaseMatching::Ignore,
                Normalization::Smart,
                AtomKind::Fuzzy,
            ),
            matcher: Matcher::new(Config::DEFAULT),
            buffer: Vec::new(),
        })
    }

    /// How well `name` matches: an exact name before a name that starts
    /// with what you typed, that before a name that holds each typed word,
    /// and scattered letters last. `None` when `name` doesn't hold the
    /// typed letters in order.
    pub(crate) fn score(&mut self, name: &str) -> Option<MatchScore> {
        let score = self
            .pattern
            .score(Utf32Str::new(name, &mut self.buffer), &mut self.matcher)?;
        let key = sort_key(name);
        let group = if key == self.folded {
            Group::Exact
        } else if key.starts_with(&self.folded) {
            Group::Prefix
        } else if self.words_all(|word| key.contains(word) || holds_initials(&key, word)) {
            Group::Name
        } else {
            Group::ScatteredName
        };
        Some(MatchScore { group, score })
    }

    /// How well the file at `path` matches, once its name, scored as
    /// `by_name`, doesn't hold each typed word. A folder that holds the
    /// words beats a name that has their letters scattered.
    fn score_path(
        &mut self,
        path: &str,
        by_name: Option<MatchScore>,
        matcher: &mut Matcher,
    ) -> Option<MatchScore> {
        let holds_words = |names: &Self| {
            let key = sort_key(path);
            names.words_all(|word| key.contains(word))
        };
        if by_name.is_some() && !holds_words(self) {
            return by_name;
        }
        // Most paths stop here, so it comes before folding them.
        let score = self
            .pattern
            .score(Utf32Str::new(path, &mut self.buffer), matcher)?;
        let group = if by_name.is_some() || holds_words(self) {
            Group::Path
        } else {
            Group::ScatteredPath
        };
        Some(MatchScore { group, score })
    }

    /// Whether `holds` is true of every typed word.
    fn words_all(&self, holds: impl Fn(&str) -> bool) -> bool {
        self.folded.split(' ').all(holds)
    }
}

/// Whether each letter of `typed` starts a word of `name`, in order, as in
/// "gl" for "grocery list". Both are folded.
fn holds_initials(name: &str, typed: &str) -> bool {
    let mut starts = name
        .split(|letter: char| !letter.is_alphanumeric())
        .filter_map(|word| word.chars().next());
    typed
        .chars()
        .all(|letter| starts.any(|start| start == letter))
}

/// A file that matches what you typed, borrowed from the list it came
/// from, so ranking allocates nothing for the files it leaves out.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scored<'a> {
    pub(crate) score: MatchScore,
    pub(crate) path: &'a str,
    /// The name the file tree shows.
    pub(crate) name: &'a str,
}

impl Scored<'_> {
    /// Better matches first. A shorter name that matches as well is the
    /// closer match.
    pub(crate) fn cmp(&self, other: &Self) -> Ordering {
        Reverse(self.score)
            .cmp(&Reverse(other.score))
            .then_with(|| self.name.len().cmp(&other.name.len()))
            .then_with(|| self.path.cmp(other.path))
    }

    fn found(&self) -> QuickOpenMatch {
        QuickOpenMatch {
            name: self.name.to_owned(),
            folder: parent_of(self.path).unwrap_or("").to_owned(),
            relative_path: self.path.to_owned(),
        }
    }
}

/// The row for the file at `path`, as quick open lists it.
pub(crate) fn file_match(path: &str) -> QuickOpenMatch {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    QuickOpenMatch {
        name: without_md(file_name).to_owned(),
        folder: parent_of(path).unwrap_or("").to_owned(),
        relative_path: path.to_owned(),
    }
}

/// The files that match what you typed.
#[derive(Debug, Default)]
pub(crate) struct Ranked {
    /// Best first.
    pub(crate) files: Vec<QuickOpenMatch>,
    /// How many of them, all before the others, hold each typed word
    /// rather than its letters scattered.
    pub(crate) with_words: usize,
}

/// Every file among `paths` that matches `query`, best first. Nothing
/// typed matches nothing.
pub(crate) fn rank<'a>(paths: impl IntoIterator<Item = &'a str>, query: &str) -> Ranked {
    let mut scored = scored(paths, query);
    scored.sort_by(Scored::cmp);
    Ranked {
        with_words: scored.partition_point(|found| found.score.holds_words()),
        files: scored.iter().map(Scored::found).collect(),
    }
}

/// Every file among `paths` that matches `query`, with how well it
/// matches, in no order.
pub(crate) fn scored<'a>(paths: impl IntoIterator<Item = &'a str>, query: &str) -> Vec<Scored<'a>> {
    let Some(mut names) = NameScorer::new(query) else {
        return Vec::new();
    };
    let mut paths_matcher = Matcher::new(Config::DEFAULT.match_paths());
    paths
        .into_iter()
        .filter_map(|path| {
            let name = without_md(path.rsplit('/').next().unwrap_or(path));
            let score = match names.score(name) {
                Some(score) if score.holds_words() => score,
                by_name => names.score_path(path, by_name, &mut paths_matcher)?,
            };
            Some(Scored { score, path, name })
        })
        .collect()
}
