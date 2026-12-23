//! What a rail page is, for the icon the interface draws for it.

use crate::FILES_PAGE;

/// The kind of a rail page or plugin: the kernel's Files page, a page of
/// a plugin Noura ships, or another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageKind {
    Files,
    Tasks,
    Calendar,
    Projects,
    Chat,
    Orbs,
    Graph,
    /// Dictation and Transcription.
    Speech,
    Other,
}

impl PageKind {
    /// The kind of the page `page_id`: a plugin's page is of its plugin's
    /// kind.
    pub fn of_page(page_id: &str) -> Self {
        if page_id == FILES_PAGE {
            return Self::Files;
        }
        if page_id == "graph" {
            return Self::Graph;
        }
        crate::plugins::split_page_id(page_id)
            .map_or(Self::Other, |(plugin, _)| Self::of_plugin(plugin))
    }

    /// The kind of the plugin `plugin_id`.
    pub fn of_plugin(plugin_id: &str) -> Self {
        match plugin_id {
            "tasks" => Self::Tasks,
            "calendar" => Self::Calendar,
            "projects" => Self::Projects,
            "chat" => Self::Chat,
            "orbs" => Self::Orbs,
            "graph" => Self::Graph,
            "dictation" | "transcription" => Self::Speech,
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PageKind;

    #[test]
    fn a_page_takes_its_plugin_s_kind() {
        assert_eq!(PageKind::of_page(crate::FILES_PAGE), PageKind::Files);
        assert_eq!(PageKind::of_page("plugin:tasks:tasks"), PageKind::Tasks);
        assert_eq!(PageKind::of_page("plugin:chat:chat"), PageKind::Chat);
        assert_eq!(PageKind::of_page("plugin:orbs:orbs"), PageKind::Orbs);
        // Another plugin's page stays other, whatever its name holds.
        assert_eq!(PageKind::of_page("plugin:acme:tasks"), PageKind::Other);
        assert_eq!(PageKind::of_page("plugin:my-tasks:board"), PageKind::Other);
        assert_eq!(PageKind::of_plugin("dictation"), PageKind::Speech);
    }
}
