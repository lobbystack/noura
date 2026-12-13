//! The Inbox: one place to start the day. It greets you, lists workspace
//! problems you can fix yourself, holds the sections enabled plugins add,
//! and shows the notes you changed last.

use std::sync::Arc;

use plugin_host::View;
#[cfg(feature = "test-hooks")]
use plugin_host::{Node, NodeKind};

use crate::{EntryKind, Page, Platform, Problem, files::shown_name, plugins::PluginSection};

/// How many notes Recent lists.
pub const RECENT_NOTES: usize = 5;

/// What the Inbox page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inbox {
    /// Today's greeting for the time of day.
    pub greeting: &'static str,
    /// What waits for you: the questions runs asked, newest first.
    pub waiting: Vec<WaitingQuestion>,
    /// Workspace problems you can fix yourself, each with links to the
    /// files it names.
    pub needs_attention: Vec<Attention>,
    /// The enabled plugins' sections, in their plugins' rail order.
    pub sections: Vec<InboxSection>,
    /// The notes whose files changed last, newest first.
    pub recent: Vec<RecentNote>,
}

/// The greeting at `hour` o'clock: Working late before 5 am, Good
/// morning until noon, Good afternoon until 6 pm, then Good evening.
pub(crate) fn greeting(hour: u8) -> &'static str {
    match hour {
        0..5 => "Working late",
        5..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    }
}

/// A question in Waiting for you, with its second line: the Orb, the
/// run's chat and how long ago it asked, such as `Noura · Trip · 6 min`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingQuestion {
    pub question: crate::AiQuestion,
    pub detail: String,
}

impl WaitingQuestion {
    pub(crate) fn of(question: crate::AiQuestion, now: jiff::Timestamp) -> Self {
        let mut parts = vec![question.orb.clone()];
        if !question.run_title.trim().is_empty() {
            parts.push(question.run_title.clone());
        }
        parts.push(ago(question.since, now));
        Self {
            detail: parts.join(" · "),
            question,
        }
    }
}

/// How long before `now` `then` was, in a word or two: `Now`, `6 min`,
/// `3 h` or `2 d`.
pub(crate) fn ago(then: jiff::Timestamp, now: jiff::Timestamp) -> String {
    let minutes = now.duration_since(then).as_secs().max(0) / 60;
    match minutes {
        0 => "Now".to_owned(),
        1..60 => format!("{minutes} min"),
        60..1440 => format!("{} h", minutes / 60),
        _ => format!("{} d", minutes / 1440),
    }
}

/// A plugin's section in the Inbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxSection {
    /// The plugin the section belongs to.
    pub plugin_id: String,
    /// The section's ID within its plugin, which a press in it names.
    pub section_id: String,
    /// The section's heading, such as "Due today".
    pub title: String,
    /// What the section shows, or why it couldn't load or draw, in words.
    /// A plugin's section shares its view with the frame it came from.
    pub content: Arc<Result<View, String>>,
}

/// The running plugins' `sections`, in their plugins' rail order, given
/// as `rail`. A section whose plugin has no page in the rail comes after
/// the others, by plugin.
pub(crate) fn ordered(rail: &[&Page], sections: Vec<PluginSection>) -> Vec<InboxSection> {
    let place = |page_id: Option<&str>| {
        page_id
            .and_then(|page_id| rail.iter().position(|page| page.id == page_id))
            .unwrap_or(usize::MAX)
    };
    let mut sections: Vec<(usize, InboxSection)> = sections
        .into_iter()
        .map(|section| {
            let place = place(section.page_id.as_deref());
            let section = InboxSection {
                plugin_id: section.plugin_id,
                section_id: section.section_id,
                title: section.title,
                content: section.content,
            };
            (place, section)
        })
        .collect();
    sections.sort_by_key(|(place, _)| *place);
    sections.into_iter().map(|(_, section)| section).collect()
}

/// A view of one text node per line.
#[cfg(feature = "test-hooks")]
pub(crate) fn lines_view(lines: &[String]) -> Result<View, String> {
    let mut nodes = vec![Node {
        id: "section".to_owned(),
        kind: NodeKind::Panel(None),
        children: Vec::new(),
    }];
    for (index, line) in lines.iter().enumerate() {
        nodes[0]
            .children
            .push(u32::try_from(index + 1).unwrap_or(u32::MAX));
        nodes.push(Node {
            id: format!("line-{index}"),
            kind: NodeKind::Text(line.clone()),
            children: Vec::new(),
        });
    }
    View::from_nodes(nodes).map_err(|error| error.to_string())
}

/// A workspace problem in Needs attention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attention {
    /// The problem in plain words.
    pub message: String,
    /// A link to each file or folder the problem names.
    pub links: Vec<FileLink>,
}

/// A link to a file or folder in the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLink {
    /// What the link says, naming its file or folder.
    pub label: String,
    pub relative_path: String,
    pub action: LinkAction,
}

/// What following a [`FileLink`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkAction {
    /// Open the file in a tab.
    Open,
    /// Show the file or folder in the file manager, for problems you fix
    /// in another app, such as a name Noura can't represent.
    Reveal,
}

impl Attention {
    pub(crate) fn of(problem: &Problem, platform: Platform) -> Self {
        let action = match problem.code.as_str() {
            "unsupported_path" | "unreadable_file" | "unreadable_folder" => LinkAction::Reveal,
            _ => LinkAction::Open,
        };
        let links = problem
            .paths
            .iter()
            .map(|path| FileLink {
                label: match action {
                    LinkAction::Open => format!("Open {path}"),
                    LinkAction::Reveal => reveal_label(path, platform),
                },
                relative_path: path.clone(),
                action,
            })
            .collect();
        Self {
            message: problem.message.clone(),
            links,
        }
    }
}

/// "Show Notes in Finder", in the words of the platform's file manager.
fn reveal_label(path: &str, platform: Platform) -> String {
    let manager = match platform {
        Platform::MacOs => "Finder",
        Platform::Windows => "Explorer",
        Platform::Linux => "the file manager",
    };
    format!("Show {path} in {manager}")
}

/// A note in Recent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentNote {
    /// The note's title: its file name without the extension.
    pub title: String,
    pub relative_path: String,
    /// Whether another note in Recent has the same title, such as
    /// `Plan.md` and `Ideas/Plan.md`, so the note shows its path to tell
    /// them apart.
    pub shares_title: bool,
}

impl RecentNote {
    /// The notes at `paths`, in their order, each marked when its title
    /// isn't unique among them.
    pub(crate) fn list(paths: &[String]) -> Vec<Self> {
        let titles: Vec<String> = paths
            .iter()
            .map(|path| {
                let name = path.rsplit('/').next().unwrap_or(path);
                shown_name(name, EntryKind::File)
            })
            .collect();
        paths
            .iter()
            .zip(&titles)
            .map(|(path, title)| Self {
                title: title.clone(),
                relative_path: path.clone(),
                shares_title: titles.iter().filter(|other| *other == title).count() > 1,
            })
            .collect()
    }
}
