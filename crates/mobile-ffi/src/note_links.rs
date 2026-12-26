//! Where the links in a note lead, for the editor that draws them and for
//! the tap that follows one.

use std::sync::Arc;

use app_core::{NoteLinks, is_external_link};
use editor_egui::resolvers::{LinkResolver, LinkState, ResolvedLink};

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum NoteLinkDestination {
    /// A file in the workspace.
    File { relative_path: String },
    /// A web page.
    Web { url: String },
}

/// The links in one note.
#[derive(uniffi::Object)]
pub struct MobileNoteLinks {
    pub(crate) links: NoteLinks,
}

#[uniffi::export]
impl MobileNoteLinks {
    /// Where a link to `target` leads, or `None` when nothing in the
    /// workspace matches it or its scheme is one Noura doesn't open.
    pub fn destination(&self, target: String) -> Option<NoteLinkDestination> {
        let target = target.trim();
        if is_external_link(target) {
            let lower = target.to_lowercase();
            let url = if lower.starts_with("www.") {
                format!("https://{target}")
            } else if lower.starts_with("http://") || lower.starts_with("https://") {
                target.to_owned()
            } else {
                return None;
            };
            return Some(NoteLinkDestination::Web { url });
        }
        self.links
            .resolve(target)
            .map(|relative_path| NoteLinkDestination::File { relative_path })
    }
}

/// Answers the editor from a note's links.
pub(crate) struct EditorLinks(pub(crate) Arc<MobileNoteLinks>);

impl EditorLinks {
    fn state(&self, leads: bool) -> LinkState {
        if leads {
            LinkState::Normal
        } else {
            LinkState::Broken {
                message: "Nothing matches this link.".into(),
            }
        }
    }
}

impl LinkResolver for EditorLinks {
    fn resolve_link(&self, url: &str) -> Option<ResolvedLink> {
        if is_external_link(url) {
            return Some(ResolvedLink::External(url.to_owned()));
        }
        self.0.links.resolve(url).map(ResolvedLink::File)
    }

    fn resolve_wikilink(&self, title: &str) -> Option<String> {
        self.0.links.resolve(title)
    }

    fn link_state(&self, url: &str) -> LinkState {
        self.state(self.resolve_link(url).is_some())
    }

    fn wikilink_state(&self, title: &str) -> LinkState {
        self.state(self.0.links.leads_somewhere(title))
    }

    fn seq(&self) -> u64 {
        self.0.links.seq()
    }
}
