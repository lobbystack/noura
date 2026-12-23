//! The editor's link lookups, answered from the note's links in
//! `app-core`: web addresses lead out of Noura, in wikilinks too, every
//! other target resolves in the workspace or leads nowhere, and `[[`
//! suggests the workspace's files, their aliases and their headings.

use app_core::{NoteEmbedState, NoteLinks, is_external_link};
use editor_egui::resolvers::{EmbeddedNote, LinkResolver, LinkState, LinkSuggestion, ResolvedLink};

/// Answers a note's editor about its links.
pub(crate) struct WorkspaceLinks {
    pub(crate) links: NoteLinks,
    /// Draws another frame when an embedded note's read ends.
    pub(crate) ctx: egui::Context,
}

impl WorkspaceLinks {
    /// What a link that names no file in the workspace says.
    fn not_in_workspace(&self) -> &'static str {
        crate::common::lang(&self.ctx).pick(
            "No file matches this link.",
            "Aucun fichier ne correspond à ce lien.",
            "Ningún archivo coincide con este enlace.",
        )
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
            None => LinkState::Broken {
                message: self.not_in_workspace().into(),
            },
        }
    }

    /// A wikilink to a web address opens it in the browser, as a click on
    /// it does, so it draws as a link that leads somewhere.
    fn wikilink_state(&self, title: &str) -> LinkState {
        if self.links.leads_somewhere(title) {
            LinkState::Normal
        } else {
            LinkState::Broken {
                message: self.not_in_workspace().into(),
            }
        }
    }

    /// An embedded note draws its title while its text loads.
    fn embed(&self, target: &str) -> Option<EmbeddedNote> {
        let ctx = self.ctx.clone();
        match self.links.embed(target, move || ctx.request_repaint())? {
            NoteEmbedState::Reading { title } => Some(EmbeddedNote {
                title,
                text: String::new(),
            }),
            NoteEmbedState::Read(note) => Some(EmbeddedNote {
                title: note.title,
                text: note.text,
            }),
        }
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
