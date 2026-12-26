//! The Inbox page's view state, which follows the files through the
//! change stream, and the running plugins' sections.

use super::{App, Change};
use crate::{
    FileLink, Inbox, LinkAction, OpenAs, PluginFrame,
    inbox::{Attention, RecentEntry, RecentGroup, RecentNote, greeting_in, ordered},
};

impl App {
    /// What the Inbox shows now, with the plugins' sections as `frame`
    /// shows them.
    pub fn inbox(&self, frame: &PluginFrame) -> Inbox {
        let lang = self.lang();
        let platform = self.platform();
        let now = self.system.now();
        let zone = self.system.time_zone();
        let locale = self.effective_locale();
        Inbox {
            greeting: greeting_in(self.system.local_hour(), lang),
            waiting: self.waiting(),
            needs_attention: Attention::of_sync(&self.folder_sync(), self.device_removed(), lang)
                .into_iter()
                .chain(
                    self.problems
                        .iter()
                        .map(|problem| Attention::of(problem, platform)),
                )
                .collect(),
            sections: ordered(&self.rail.ordered(), self.plugin_sections(frame)),
            recent: RecentNote::list_in(&self.recent, now, &zone, &locale),
            recent_groups: RecentGroup::list_in(&self.gallery, now, &zone, &locale),
        }
    }

    /// Return the thumbnail preview for a Files gallery card, queuing
    /// background generation on first request.
    pub fn gallery_preview(
        &self,
        relative_path: &str,
        mtime_ns: i64,
        kind: crate::FileKind,
    ) -> crate::GalleryPreview {
        let Some(workspace) = self.workspace.as_ref() else {
            return crate::GalleryPreview::None;
        };
        let engine = workspace.shared_engine();
        self.session
            .gallery_previews
            .get_or_request(&engine, relative_path, mtime_ns, kind)
    }

    /// Follow a link from the Inbox: open its file as `how` says, the way
    /// the file tree opens one, or show it in the file manager.
    pub fn follow_link(&mut self, link: &FileLink, how: OpenAs) {
        match link.action {
            LinkAction::Open => self.open_file(&link.relative_path, how),
            LinkAction::Reveal => self.reveal(&link.relative_path),
            LinkAction::Settings(section) => self.open_settings_at(section),
        }
    }

    /// `frame`'s Inbox sections, and in tests the ones they added.
    fn plugin_sections(&self, frame: &PluginFrame) -> Vec<crate::plugins::PluginSection> {
        #[cfg_attr(not(feature = "test-hooks"), allow(unused_mut))]
        let mut sections = frame.inbox_sections();
        #[cfg(feature = "test-hooks")]
        sections.extend(self.test_inbox_sections.iter().cloned());
        sections
    }

    /// Show an Inbox section of the plugin `plugin_id`, headed `title`,
    /// with a line of text for each of `lines` or the error it holds. The
    /// section takes the place of the rail page `page_id`, as a running
    /// plugin's does.
    #[cfg(feature = "test-hooks")]
    pub fn add_inbox_section(
        &mut self,
        plugin_id: &str,
        page_id: Option<&str>,
        title: &str,
        lines: Result<Vec<String>, String>,
    ) {
        let content = lines.and_then(|lines| crate::inbox::lines_view(&lines));
        self.test_inbox_sections
            .push(crate::plugins::PluginSection {
                plugin_id: plugin_id.to_owned(),
                section_id: plugin_id.to_owned(),
                title: title.to_owned(),
                page_id: page_id.map(str::to_owned),
                content: std::sync::Arc::new(content),
            });
        self.listeners.emit(Change::Inbox);
    }

    /// Running plugins draw their Inbox sections again on their own
    /// threads, once for each listing of the files.
    pub(super) fn reload_inbox_sections(&mut self) {
        self.session.plugins().files_changed(self.listing_seen);
    }

    /// Show the notes and files changed last in a new listing of the files.
    pub(super) fn set_recent(&mut self, recent: Vec<RecentEntry>, gallery: Vec<RecentEntry>) {
        if self.recent != recent || self.gallery != gallery {
            self.recent = recent;
            self.gallery = gallery;
            self.listeners.emit(Change::Inbox);
        }
    }
}
