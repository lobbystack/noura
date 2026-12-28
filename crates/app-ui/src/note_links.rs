//! The editor's link lookups, answered from the note's links in
//! `app-core`: web addresses lead out of Noura, in wikilinks too, every
//! other target resolves in the workspace or leads nowhere, and `[[`
//! suggests the workspace's files, their aliases and their headings.

use app_core::{NoteEmbedState, NoteLinks, NoteSections, is_external_link};
use editor_egui::resolvers::{
    EmbeddedNote, LinkResolver, LinkState, LinkSuggestion, ResolvedLink, Sections,
};

/// Answers a note's editor about its links.
pub(crate) struct WorkspaceLinks {
    pub(crate) links: NoteLinks,
    /// Draws another frame when an embedded note's read ends.
    pub(crate) ctx: egui::Context,
    /// Whether these are an embedded note's links. The editor holds only
    /// the start of its text, so its file says which sections it has.
    pub(crate) embedded: bool,
}

impl WorkspaceLinks {
    /// How a link to `target`, which names no file in the workspace,
    /// draws: quietly when following it offers to create the note, and as
    /// any link when it leads to a section of the embedded note.
    fn missing(&self, target: &str) -> LinkState {
        if self.embedded && target.trim_start().starts_with('#') {
            let ctx = self.ctx.clone();
            let holds = self.links.file_holds(target, move || ctx.request_repaint());
            if holds.unwrap_or(true) {
                return LinkState::Normal;
            }
        }
        if self.links.can_create(target) {
            return LinkState::NotWritten;
        }
        LinkState::Broken {
            message: crate::common::lang(&self.ctx)
                .pick(
                    "No file matches this link.",
                    "Aucun fichier ne correspond à ce lien.",
                    "Ningún archivo coincide con este enlace.",
                )
                .into(),
        }
    }
}

impl LinkResolver for WorkspaceLinks {
    fn resolve_link(&self, url: &str) -> Option<ResolvedLink> {
        if is_external_link(url) {
            return Some(ResolvedLink::External(url.to_owned()));
        }
        self.links.resolve(url).map(ResolvedLink::File)
    }

    fn resolve_wikilink(&self, title: &str) -> Option<String> {
        self.links.resolve(title)
    }

    fn link_state(&self, url: &str) -> LinkState {
        match self.resolve_link(url) {
            Some(_) => LinkState::Normal,
            None => self.missing(url),
        }
    }

    /// A wikilink to a web address opens it in the browser, as a click on
    /// it does, so it draws as a link that leads somewhere.
    fn wikilink_state(&self, title: &str) -> LinkState {
        if self.links.leads_somewhere(title) {
            LinkState::Normal
        } else {
            self.missing(title)
        }
    }

    /// An embedded note draws its title while its text loads.
    fn embed(&self, target: &str) -> Option<EmbeddedNote> {
        let ctx = self.ctx.clone();
        match self.links.embed(target, move || ctx.request_repaint())? {
            // No text yet, so no link leads from it.
            NoteEmbedState::Reading { title } => Some(EmbeddedNote {
                path: String::new(),
                title,
                text: String::new(),
            }),
            NoteEmbedState::Read(note) => Some(EmbeddedNote {
                path: note.path,
                title: note.title,
                text: note.text,
            }),
        }
    }

    fn embedded_links(&self, path: &str) -> Option<Box<dyn LinkResolver>> {
        Some(Box::new(Self {
            links: self.links.of(path),
            ctx: self.ctx.clone(),
            embedded: true,
        }))
    }

    fn sections(&self, text: &str) -> Sections {
        let sections = NoteSections::new(text.to_owned());
        Box::new(move |target| sections.holds(target))
    }

    /// The workspace files or headings `app-core` suggests for what's
    /// typed. Another note's headings draw once their read ends.
    fn suggest(&self, typed: &str, text: &str) -> Vec<LinkSuggestion> {
        let ctx = self.ctx.clone();
        self.links
            .suggest(typed, text, move || ctx.request_repaint())
            .into_iter()
            .map(|found| LinkSuggestion {
                name: found.name,
                folder: found.folder,
                link: found.link,
                alias_of: found.alias_of,
            })
            .collect()
    }

    fn seq(&self) -> u64 {
        self.links.seq() ^ self.links.embeds_seq().rotate_left(32)
    }
}
