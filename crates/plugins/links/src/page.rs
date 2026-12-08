//! The Links page as `ui` nodes: the title of the file you're looking at,
//! then its backlinks, its unlinked mentions and its outgoing links, and
//! what each row and button asks for.
//!
//! A section shows [`SHORT`] rows until you press Show all, then up to
//! its own limit, which keeps the view well under the 10,000 nodes Noura
//! draws. Each linking or mentioning file is a list of its own: its title
//! first, with how many links it holds, then one row per link.

use std::collections::{BTreeMap, BTreeSet};

use plugin_sdk::{
    Error, Heading, HeadingLevel, Icon, Node, NodeKind, TextRange, View,
    workspace::{Backlink, LinkPlace, MentioningFile, MentioningFiles, OutgoingLink, Snippet},
};

/// The page's ID.
pub(crate) const PAGE: &str = "links";

/// Rows a section shows before you press Show all, a file's title counting
/// as one.
pub(crate) const SHORT: usize = 30;

/// What a section that can't read its links shows.
pub(crate) const READ_FAILED: &str = "Couldn't read the links.";

/// What Unlinked mentions shows when its search stopped early.
pub(crate) const PARTIAL: &str = "Noura searched only some notes.";

/// A section of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Section {
    Backlinks,
    Unlinked,
    Outgoing,
}

impl Section {
    /// The rows the section shows after Show all. Each backlink row costs
    /// a node, and each unlinked mention three: its list, its row and its
    /// Link button.
    fn long(self) -> usize {
        match self {
            Self::Backlinks => 3_000,
            Self::Unlinked => 1_000,
            Self::Outgoing => 1_000,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Backlinks => "backlinks",
            Self::Unlinked => "unlinked",
            Self::Outgoing => "outgoing",
        }
    }
}

/// What a row or a button asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// Open the file, with the text between the offsets selected.
    Open {
        path: String,
        range: Option<(u32, u32)>,
    },
    /// Turn the mention between the offsets into a link to `target`.
    Link {
        source: String,
        range: (u32, u32),
        revision: String,
        target: String,
    },
    /// Open or close Unlinked mentions.
    ToggleUnlinked,
    /// Show every row of a section.
    ShowAll(Section),
}

/// A link that couldn't be made, under the file it was in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub(crate) path: String,
    pub(crate) message: String,
}

/// The links around the file at `path`.
pub(crate) struct Links {
    pub(crate) path: String,
    pub(crate) backlinks: Result<Vec<Backlink>, Error>,
    pub(crate) outgoing: Result<Vec<OutgoingLink>, Error>,
    /// None while Unlinked mentions is closed.
    pub(crate) unlinked: Option<Result<MentioningFiles, Error>>,
}

/// How the page shows its sections.
#[derive(Default)]
pub(crate) struct Shown<'a> {
    pub(crate) all: BTreeSet<Section>,
    pub(crate) problem: Option<&'a Problem>,
}

/// A view and what its rows and buttons ask for, by node ID.
pub(crate) struct Drawn {
    pub(crate) nodes: Vec<Node>,
    pub(crate) actions: BTreeMap<String, Action>,
}

/// The page while no file is open.
pub(crate) fn nothing_open() -> Drawn {
    let mut view = View::panel("root", Some("Links"));
    view.empty_state(View::ROOT, "empty", "No note open", None, Some(Icon::Note));
    Drawn {
        nodes: view.into_nodes(),
        actions: BTreeMap::new(),
    }
}

/// The page when Noura couldn't say which file is open.
pub(crate) fn failed() -> Drawn {
    let mut view = View::panel("root", Some("Links"));
    view.text(View::ROOT, "problem", READ_FAILED);
    Drawn {
        nodes: view.into_nodes(),
        actions: BTreeMap::new(),
    }
}

/// The page for the file `links` names.
pub(crate) fn page(links: &Links, shown: &Shown) -> Drawn {
    let mut page = Page {
        view: View::panel("root", Some("Links")),
        actions: BTreeMap::new(),
        shown,
    };
    page.view
        .page_heading(View::ROOT, "title", &title_of(&links.path), None, None);
    page.backlinks(links);
    page.unlinked(links);
    page.outgoing(links);
    Drawn {
        nodes: page.view.into_nodes(),
        actions: page.actions,
    }
}

/// What `event` asks for on a page drawn with `actions`: a press of one of
/// its buttons, or one of its rows opened.
pub(crate) fn action_for(
    actions: &BTreeMap<String, Action>,
    event: &plugin_sdk::Event,
) -> Option<Action> {
    let action = match event {
        plugin_sdk::Event::Pressed(node) => actions.get(node)?,
        plugin_sdk::Event::Activated(target) => actions.get(&target.item)?,
        _ => return None,
    };
    let pressed = matches!(event, plugin_sdk::Event::Pressed(_));
    (pressed != matches!(action, Action::Open { .. })).then(|| action.clone())
}

/// The name the file tree shows for `path`: its file name without `.md`.
pub(crate) fn title_of(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name).to_owned()
}

/// How many rows of each group fit in `limit` rows, a group's title
/// counting as one row: each group in turn, until a group's title and one
/// of its rows no longer fit. Returns the rows shown of each group shown,
/// and how many rows the groups hold that don't show.
pub(crate) fn fit(sizes: &[usize], limit: usize) -> (Vec<usize>, usize) {
    let mut left = limit;
    let mut shown = Vec::new();
    for &size in sizes {
        if left < 2 {
            break;
        }
        let take = size.min(left - 1);
        shown.push(take);
        left -= 1 + take;
    }
    let total: usize = sizes.iter().sum();
    let hidden = total - shown.iter().sum::<usize>();
    (shown, hidden)
}

/// The text of a snippet, with the link or the mention as written.
fn snippet_text(snippet: &Snippet) -> String {
    format!("{}{}{}", snippet.before, snippet.highlight, snippet.after)
}

fn pair(range: TextRange) -> (u32, u32) {
    (range.start, range.end)
}

struct Page<'a> {
    view: View,
    actions: BTreeMap<String, Action>,
    shown: &'a Shown<'a>,
}

impl Page<'_> {
    fn limit(&self, section: Section) -> usize {
        if self.shown.all.contains(&section) {
            section.long()
        } else {
            SHORT
        }
    }

    fn heading(&mut self, section: Section, text: &str, count: Option<usize>) -> u32 {
        let heading = Heading {
            text: text.to_owned(),
            level: HeadingLevel::Section,
            detail: count.map(|count| count.to_string()),
            icon: None,
        };
        self.view
            .add(View::ROOT, section.id(), NodeKind::Heading(heading))
    }

    /// A list for one file, opened on one click, with the file's title as
    /// its first row.
    fn file_list(&mut self, id: &str, title: &str, count: usize, open: Action) -> u32 {
        let list = self.view.list(View::ROOT, id, title);
        self.view.open_on_click(list);
        let row = format!("{id}-file");
        self.view.item(list, &row, title, Some(&count.to_string()));
        self.actions.insert(row, open);
        list
    }

    /// Show all while rows don't show, or how many still don't after it.
    fn more(&mut self, section: Section, hidden: usize) {
        if hidden == 0 {
            return;
        }
        let id = format!("{}-all", section.id());
        if self.shown.all.contains(&section) {
            self.view.text(View::ROOT, &id, &format!("{hidden} more"));
        } else {
            self.view.button(View::ROOT, &id, "Show all");
            self.actions.insert(id, Action::ShowAll(section));
        }
    }

    fn backlinks(&mut self, links: &Links) {
        let section = Section::Backlinks;
        let files = match &links.backlinks {
            Ok(files) => files,
            Err(_) => {
                self.heading(section, "Backlinks", None);
                self.view.text(View::ROOT, "backlinks-problem", READ_FAILED);
                return;
            }
        };
        self.heading(section, "Backlinks", Some(files.len()));
        if files.is_empty() {
            self.view.text(View::ROOT, "backlinks-none", "No backlinks");
            return;
        }
        let sizes: Vec<usize> = files.iter().map(|file| file.links.len()).collect();
        let (shown, hidden) = fit(&sizes, self.limit(section));
        for (index, (file, take)) in files.iter().zip(shown).enumerate() {
            let id = format!("backlink-{index}");
            let first = file.links.iter().find_map(|link| link.range).map(pair);
            let open = Action::Open {
                path: file.path.clone(),
                range: first,
            };
            let list = self.file_list(&id, &file.title, file.links.len(), open);
            for (number, link) in file.links.iter().take(take).enumerate() {
                let label = match (&link.place, &link.snippet) {
                    (LinkPlace::Property(name), _) => name.clone(),
                    (LinkPlace::Body, Some(snippet)) => snippet_text(snippet),
                    (LinkPlace::Body, None) => file.title.clone(),
                };
                let row = format!("{id}-{number}");
                self.view.item(list, &row, &label, None);
                let open = Action::Open {
                    path: file.path.clone(),
                    range: link.range.map(pair),
                };
                self.actions.insert(row, open);
            }
        }
        self.more(section, hidden);
    }

    fn unlinked(&mut self, links: &Links) {
        let section = Section::Unlinked;
        let count = match &links.unlinked {
            Some(Ok(found)) => Some(found.files.len()),
            _ => None,
        };
        let heading = self.heading(section, "Unlinked mentions", count);
        let (toggle, label) = if links.unlinked.is_some() {
            ("unlinked-hide", "Hide")
        } else {
            ("unlinked-show", "Show")
        };
        self.view.button(heading, toggle, label);
        self.actions
            .insert(toggle.to_owned(), Action::ToggleUnlinked);
        let found = match &links.unlinked {
            None => return,
            Some(Err(_)) => {
                self.view.text(View::ROOT, "unlinked-problem", READ_FAILED);
                return;
            }
            Some(Ok(found)) => found,
        };
        self.mentions(links, &found.files);
        // Other notes may name the file too.
        if !found.complete {
            self.view.text(View::ROOT, "unlinked-partial", PARTIAL);
        }
    }

    /// Each file of Unlinked mentions, with a row and a Link button for
    /// each of its mentions.
    fn mentions(&mut self, links: &Links, files: &[MentioningFile]) {
        let section = Section::Unlinked;
        let sizes: Vec<usize> = files.iter().map(|file| file.mentions.len()).collect();
        let (shown, hidden) = fit(&sizes, self.limit(section));
        // A problem with a file that no longer shows goes under the
        // heading.
        if let Some(problem) = self.shown.problem
            && !files[..shown.len()]
                .iter()
                .any(|file| file.path == problem.path)
        {
            self.view
                .text(View::ROOT, "unlinked-problem", &problem.message);
        }
        if files.is_empty() {
            self.view
                .text(View::ROOT, "unlinked-none", "No unlinked mentions");
            return;
        }
        for (index, (file, take)) in files.iter().zip(shown).enumerate() {
            let id = format!("unlinked-{index}");
            let open = Action::Open {
                path: file.path.clone(),
                range: file.mentions.first().map(|mention| pair(mention.range)),
            };
            self.file_list(&id, &file.title, file.mentions.len(), open);
            for (number, mention) in file.mentions.iter().take(take).enumerate() {
                let id = format!("{id}-{number}");
                let list = self.view.list(View::ROOT, &id, &file.title);
                self.view.open_on_click(list);
                let label = mention
                    .snippet
                    .as_ref()
                    .map_or_else(|| mention.text.clone(), snippet_text);
                let row = format!("{id}-text");
                self.view.item(list, &row, &label, None);
                let open = Action::Open {
                    path: file.path.clone(),
                    range: Some(pair(mention.range)),
                };
                self.actions.insert(row, open);
                let button = format!("{id}-link");
                self.view.button(View::ROOT, &button, "Link");
                let link = Action::Link {
                    source: file.path.clone(),
                    range: pair(mention.range),
                    revision: file.revision.clone(),
                    target: links.path.clone(),
                };
                self.actions.insert(button, link);
            }
            if let Some(problem) = self
                .shown
                .problem
                .filter(|problem| problem.path == file.path)
            {
                self.view
                    .text(View::ROOT, &format!("{id}-problem"), &problem.message);
            }
        }
        self.more(section, hidden);
    }

    fn outgoing(&mut self, links: &Links) {
        let section = Section::Outgoing;
        let all = match &links.outgoing {
            Ok(all) => all,
            Err(_) => {
                self.heading(section, "Outgoing links", None);
                self.view.text(View::ROOT, "outgoing-problem", READ_FAILED);
                return;
            }
        };
        // Each file once, and each missing target once, whatever its case.
        let mut seen = BTreeSet::new();
        let distinct: Vec<&OutgoingLink> = all
            .iter()
            .filter(|link| {
                seen.insert(match &link.path {
                    Some(path) => (true, path.clone()),
                    None => (false, link.target.to_lowercase()),
                })
            })
            .collect();
        self.heading(section, "Outgoing links", Some(distinct.len()));
        if distinct.is_empty() {
            self.view
                .text(View::ROOT, "outgoing-none", "No outgoing links");
            return;
        }
        let limit = self.limit(section);
        let shown = &distinct[..distinct.len().min(limit)];
        if shown.iter().any(|link| link.path.is_some()) {
            let list = self
                .view
                .list(View::ROOT, "outgoing-list", "Outgoing links");
            self.view.open_on_click(list);
            for (index, link) in shown.iter().enumerate() {
                let Some(path) = &link.path else { continue };
                let row = format!("outgoing-{index}");
                self.view.item(list, &row, &link.title, None);
                let open = Action::Open {
                    path: path.clone(),
                    range: None,
                };
                self.actions.insert(row, open);
            }
        }
        // A link that leads nowhere shows as text, which nothing opens.
        for (index, link) in shown.iter().enumerate() {
            if link.path.is_none() {
                self.view
                    .text(View::ROOT, &format!("outgoing-{index}"), &link.title);
            }
        }
        self.more(section, distinct.len() - shown.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_keeps_whole_groups_then_cuts_the_next_one_after_its_title() {
        assert_eq!(fit(&[2, 3], 30), (vec![2, 3], 0));
        assert_eq!(fit(&[2, 3, 4], 6), (vec![2, 2], 5));
        // A title with no room for one of its rows doesn't show.
        assert_eq!(fit(&[2, 3], 4), (vec![2], 3));
        assert_eq!(fit(&[], 30), (vec![], 0));
        assert_eq!(fit(&[5], 0), (vec![], 5));
    }

    #[test]
    fn a_title_is_the_file_name_without_md() {
        assert_eq!(title_of("Notes/Plan.md"), "Plan");
        assert_eq!(title_of("Garden.md"), "Garden");
        assert_eq!(title_of("Scans/Soil.pdf"), "Soil.pdf");
        assert_eq!(title_of("Notes/Plan.md.md"), "Plan.md");
    }
}
