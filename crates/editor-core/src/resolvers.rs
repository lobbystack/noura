//! Link lookups the embedding app answers. The editor never reads the
//! workspace, opens files or contacts a website itself: it asks a
//! [`LinkResolver`] where a link leads and reports what the user opened.

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolvedLink {
    /// A file in the workspace, named however the embedding app names files.
    File(String),
    /// An address outside the workspace, such as a web page.
    External(String),
}

/// How a link draws, and why when it doesn't lead anywhere useful.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    Normal,
    Warning {
        message: String,
    },
    /// Leads to a note nobody has written yet, which following the link
    /// can create.
    NotWritten,
    Broken {
        message: String,
    },
}

impl LinkState {
    /// Whether the link leads to something that exists.
    pub fn leads_somewhere(&self) -> bool {
        !matches!(self, Self::NotWritten | Self::Broken { .. })
    }
}

/// Whether a link target such as `#Beds` names a part of one text.
pub type Sections = Box<dyn Fn(&str) -> bool + Send>;

/// Answers the editor's link lookups. It is `Send` so a document can move
/// with the window that shows it.
pub trait LinkResolver: Send {
    /// Where a Markdown link's destination leads, or `None` if it leads
    /// nowhere.
    fn resolve_link(&self, url: &str) -> Option<ResolvedLink>;

    /// The file a wikilink target such as `[[Notes]]` names, or `None` if no
    /// file matches.
    fn resolve_wikilink(&self, title: &str) -> Option<String>;

    /// How a Markdown link draws.
    fn link_state(&self, url: &str) -> LinkState;

    /// How a wikilink draws.
    fn wikilink_state(&self, title: &str) -> LinkState;

    /// The note an `![[target]]` embed shows, or `None` when the target
    /// names no note. Answering reads the note and writes nothing.
    fn embed(&self, _target: &str) -> Option<EmbeddedNote> {
        None
    }

    /// The lookups for the links in the text of the embedded note at
    /// `path`, an [`EmbeddedNote::path`]: they lead from that note. `None`
    /// when they aren't known, and its links then draw as if they lead
    /// somewhere.
    fn embedded_links(&self, _path: &str) -> Option<Box<dyn LinkResolver>> {
        None
    }

    /// Which links with only a `#heading` or `#^id` part lead somewhere in
    /// `text`, the text of the note that holds them. The editor asks once
    /// per version of the text, and draws the others as
    /// [`Self::link_state`] and [`Self::wikilink_state`] say.
    fn sections(&self, _text: &str) -> Sections {
        Box::new(|_| false)
    }

    /// What to offer when `[[typed` is being typed, best first: files, or
    /// after `#` a note's headings. `text` is the note's text, for the
    /// headings `[[#` offers. The editor lists them and puts the picked
    /// one's [`link`](LinkSuggestion::link) in place of what's typed.
    fn suggest(&self, _typed: &str, _text: &str) -> Vec<LinkSuggestion> {
        Vec::new()
    }

    /// Changes whenever an answer could change, as when files appear,
    /// move or change.
    fn seq(&self) -> u64 {
        0
    }
}

/// A file, a note's alias or a heading in a note that typing `[[`
/// offers to link to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkSuggestion {
    /// What the list shows for the file or heading.
    pub name: String,
    /// The folder the list shows beside the name, when it has to tell
    /// files of the same name apart. `""` is the top of the workspace.
    pub folder: Option<String>,
    /// What picking the file puts between `[[` and `]]`.
    pub link: String,
    /// For an alias, the note's name, which the list shows beside the
    /// alias.
    pub alias_of: Option<String>,
}

/// What an embedded note shows: its title and the start of its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbeddedNote {
    /// Where the note is, as the embedding app names it. A link opened in
    /// its text carries it as [`OpenedLink::from`].
    pub path: String,
    pub title: String,
    pub text: String,
}

/// A resolver that finds nothing: every link and wikilink leads nowhere.
#[derive(Clone, Copy, Debug, Default)]
pub struct NotFound;

/// What [`NotFound`] says about every link.
pub const NOT_FOUND_MESSAGE: &str = "Nothing matches this link.";

impl LinkResolver for NotFound {
    fn resolve_link(&self, _url: &str) -> Option<ResolvedLink> {
        None
    }

    fn resolve_wikilink(&self, _title: &str) -> Option<String> {
        None
    }

    fn link_state(&self, _url: &str) -> LinkState {
        LinkState::Broken {
            message: NOT_FOUND_MESSAGE.into(),
        }
    }

    fn wikilink_state(&self, _title: &str) -> LinkState {
        LinkState::Broken {
            message: NOT_FOUND_MESSAGE.into(),
        }
    }
}

/// A link the user opened. The embedding app finds where it leads and
/// follows it; the editor opens and creates nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedLink {
    /// The link's target as the note writes it: a wikilink's target, or a
    /// Markdown link's destination.
    pub target: String,
    /// Whether it's a `[[target]]` link.
    pub wikilink: bool,
    /// Whether to open it in a new tab and keep the current one, as
    /// Cmd-click, Ctrl-click and a middle-click ask.
    pub new_tab: bool,
    /// The [`path`](EmbeddedNote::path) of the embedded note whose text
    /// holds the link, or `None` for a link of the note itself.
    pub from: Option<String>,
}
