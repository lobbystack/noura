//! The Inbox page's view state, which follows the files through the
//! change stream, and the running plugins' sections.

use super::{App, Change};
use crate::{
    FileLink, Inbox, LinkAction, OpenAs, PluginFrame,
    inbox::{Attention, RecentNote, WaitingQuestion, greeting, ordered},
};

impl App {
    /// What the Inbox shows now, with the plugins' sections as `frame`
    /// shows them.
    pub fn inbox(&self, frame: &PluginFrame) -> Inbox {
        let platform = self.platform();
        Inbox {
            greeting: greeting(self.system.local_hour()),
            waiting: self
                .ai_waiting_questions()
                .into_iter()
                .map(|question| WaitingQuestion::of(question, self.system.now()))
                .collect(),
            needs_attention: self
                .problems
                .iter()
                .map(|problem| Attention::of(problem, platform))
                .collect(),
            sections: ordered(&self.rail.ordered(), self.plugin_sections(frame)),
            recent: RecentNote::list(&self.recent),
        }
    }

    /// Reply to a question in Waiting for you in words of your own: open
    /// the AI page, where the run's chat takes your answer.
    pub fn reply_to_ai_question(&mut self, _question: &crate::AiQuestion) {
        let page = crate::plugins::page_id(crate::ai::orbs::ORB_PLUGIN, "ai");
        self.open_page(&page, OpenAs::Kept);
    }

    /// Follow a link from the Inbox: open its file as `how` says, the way
    /// the file tree opens one, or show it in the file manager.
    pub fn follow_link(&mut self, link: &FileLink, how: OpenAs) {
        match link.action {
            LinkAction::Open => self.open_file(&link.relative_path, how),
            LinkAction::Reveal => self.reveal(&link.relative_path),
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

    /// Show the notes changed last in a new listing of the files.
    pub(super) fn set_recent(&mut self, recent: Vec<String>) {
        if self.recent != recent {
            self.recent = recent;
            self.listeners.emit(Change::Inbox);
        }
    }
}
