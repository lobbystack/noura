//! Finding files by name, as search does when you type.
//!
//! A file matches when its name holds every typed word's letters in
//! order, or failing that, its path does, folders and extension included,
//! so "groceries.md" finds Groceries.md. Name matches come before path
//! matches, an exact name before a name that starts with what you typed,
//! and that before other name matches. Within each group,
//! `nucleo-matcher` ranks consecutive letters and word starts above
//! scattered letters, ignoring case and accents.

use std::cmp::{Ordering, Reverse};

use nucleo_matcher::{
    Config, Matcher, Utf32Str,
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
};

use crate::{
    EntryKind,
    files::{parent_of, shown_name, sort_key},
};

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
    /// The path, folders and extension included, holds the letters.
    Path,
    /// The name holds the letters.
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
    /// with what you typed, and that before other matches. `None` when
    /// `name` doesn't hold the typed letters in order.
    pub(crate) fn score(&mut self, name: &str) -> Option<MatchScore> {
        let score = self
            .pattern
            .score(Utf32Str::new(name, &mut self.buffer), &mut self.matcher)?;
        let key = sort_key(name);
        let group = if key == self.folded {
            Group::Exact
        } else if key.starts_with(&self.folded) {
            Group::Prefix
        } else {
            Group::Name
        };
        Some(MatchScore { group, score })
    }
}

struct Ranked {
    score: MatchScore,
    found: QuickOpenMatch,
}

impl Ranked {
    fn cmp(&self, other: &Self) -> Ordering {
        Reverse(self.score)
            .cmp(&Reverse(other.score))
            // A shorter name that matches as well is the closer match.
            .then_with(|| self.found.name.len().cmp(&other.found.name.len()))
            .then_with(|| self.found.relative_path.cmp(&other.found.relative_path))
    }
}

/// The row for the file at `path`, as quick open lists it.
pub(crate) fn file_match(path: &str) -> QuickOpenMatch {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    QuickOpenMatch {
        name: shown_name(file_name, EntryKind::File),
        folder: parent_of(path).unwrap_or("").to_owned(),
        relative_path: path.to_owned(),
    }
}

/// Every file among `paths` that matches `query`, best first. Nothing
/// typed matches nothing.
pub(crate) fn rank<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    query: &str,
) -> Vec<QuickOpenMatch> {
    rank_scored(paths, query)
        .into_iter()
        .map(|(_, found)| found)
        .collect()
}

/// [`rank`], with how well each file matches.
pub(crate) fn rank_scored<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    query: &str,
) -> Vec<(MatchScore, QuickOpenMatch)> {
    let Some(mut names) = NameScorer::new(query) else {
        return Vec::new();
    };
    let mut paths_matcher = Matcher::new(Config::DEFAULT.match_paths());
    let mut buffer = Vec::new();
    let mut ranked: Vec<Ranked> = paths
        .into_iter()
        .filter_map(|path| {
            let file_name = path.rsplit('/').next().unwrap_or(path);
            let name = shown_name(file_name, EntryKind::File);
            let folder = parent_of(path).unwrap_or("");
            let score = match names.score(&name) {
                Some(score) => score,
                None => MatchScore {
                    group: Group::Path,
                    score: names
                        .pattern
                        .score(Utf32Str::new(path, &mut buffer), &mut paths_matcher)?,
                },
            };
            Some(Ranked {
                score,
                found: QuickOpenMatch {
                    name,
                    folder: folder.to_owned(),
                    relative_path: path.to_owned(),
                },
            })
        })
        .collect();
    ranked.sort_by(Ranked::cmp);
    ranked
        .into_iter()
        .map(|ranked| (ranked.score, ranked.found))
        .collect()
}
