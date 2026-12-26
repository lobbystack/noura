//! The rail: the pages a window can show, starting with Files (whose
//! overview is the Inbox) followed by enabled plugin pages.

/// The rail page for workspace files, whose overview tab shows the Inbox.
pub const FILES_PAGE: &str = "files";

/// The Chat plugin's page.
pub const CHAT_PAGE: &str = "plugin:chat:chat";

/// The Orbs plugin's page.
pub const ORBS_PAGE: &str = "plugin:orbs:orbs";

/// The default rail order of Noura's own pages, before you move any:
/// Files, Chat, Orbs, Tasks, Calendar, Projects and Graph.
const FIRST_PARTY_ORDER: [&str; 7] = [
    FILES_PAGE,
    CHAT_PAGE,
    ORBS_PAGE,
    "plugin:tasks:tasks",
    "plugin:calendar:calendar",
    "plugin:projects:projects",
    "plugin:graph:graph",
];

/// A page in the rail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: String,
    pub title: String,
}

/// The pages registered so far, in the order they arrived, and the order
/// you gave the open workspace's rail.
#[derive(Debug, Clone)]
pub(crate) struct Rail {
    pages: Vec<Page>,
    /// Page IDs in the order you left them, including pages that aren't
    /// registered now, such as a disabled plugin's, so they come back to
    /// their place. Empty until you move a page.
    saved: Vec<String>,
}

impl Default for Rail {
    /// The kernel's page, which every window has whatever plugins are on:
    /// Files (whose overview tab shows the Inbox).
    fn default() -> Self {
        Self {
            pages: vec![Page {
                id: FILES_PAGE.to_owned(),
                title: "Files".to_owned(),
            }],
            saved: Vec::new(),
        }
    }
}

impl Rail {
    /// The saved order, as the view state keeps it.
    pub(crate) fn saved_order(&self) -> &[String] {
        &self.saved
    }

    /// Whether the user has reordered the rail.
    pub(crate) fn has_custom_order(&self) -> bool {
        !self.saved.is_empty()
    }

    /// Clear any custom rail order so pages return to the default order.
    pub(crate) fn reset_order(&mut self) -> bool {
        if self.saved.is_empty() {
            return false;
        }
        self.saved.clear();
        true
    }

    /// Use a saved order, such as the open workspace's.
    pub(crate) fn set_saved_order(&mut self, order: Vec<String>) {
        let mut saved: Vec<String> = Vec::with_capacity(order.len());
        for id in order {
            if !saved.contains(&id) {
                saved.push(id);
            }
        }
        self.saved = saved;
    }

    /// Every page ID in rail order, registered or not: Files first
    /// until you move it, then the saved order, then Noura's own pages, then
    /// the others by name.
    fn full_order(&self) -> Vec<&str> {
        let mut order: Vec<&str> = Vec::new();
        if !self.saved.iter().any(|id| id == FILES_PAGE) && self.page(FILES_PAGE).is_some() {
            order.push(FILES_PAGE);
        }
        // First-party pages that arrive take the legacy rail's places, so
        // the order doesn't hang on which plugin started first.
        let first_party = FIRST_PARTY_ORDER
            .into_iter()
            .filter(|id| self.page(id).is_some());
        // Your own plugins' pages follow by name, so they keep their places
        // whichever starts first.
        let mut rest: Vec<&Page> = self.pages.iter().collect();
        rest.sort_by_cached_key(|page| (page.title.to_lowercase(), page.id.clone()));
        let ids = self
            .saved
            .iter()
            .map(String::as_str)
            .chain(first_party)
            .chain(rest.into_iter().map(|page| page.id.as_str()));
        for id in ids {
            if !order.contains(&id) {
                order.push(id);
            }
        }
        order
    }

    /// The registered pages in rail order.
    pub(crate) fn ordered(&self) -> Vec<&Page> {
        self.full_order()
            .into_iter()
            .filter_map(|id| self.page(id))
            .collect()
    }

    /// Put the page `id` at `index` in the rail. Returns whether the
    /// order changed.
    pub(crate) fn move_page(&mut self, id: &str, index: usize) -> bool {
        let mut shown: Vec<String> = self.ordered().iter().map(|page| page.id.clone()).collect();
        let Some(from) = shown.iter().position(|shown| shown == id) else {
            return false;
        };
        let page = shown.remove(from);
        let to = index.min(shown.len());
        if to == from {
            return false;
        }
        shown.insert(to, page);
        // Pages that aren't registered keep their slots; the registered
        // ones fill theirs in the new order.
        let mut moved = shown.into_iter();
        let saved: Vec<String> = self
            .full_order()
            .into_iter()
            .map(|slot| match self.page(slot) {
                Some(_) => moved.next().unwrap_or_default(),
                None => slot.to_owned(),
            })
            .collect();
        self.saved = saved;
        true
    }

    /// Add a page, or rename one that is already there.
    pub(crate) fn register(&mut self, id: &str, title: &str) {
        match self.pages.iter_mut().find(|page| page.id == id) {
            Some(page) => title.clone_into(&mut page.title),
            None => self.pages.push(Page {
                id: id.to_owned(),
                title: title.to_owned(),
            }),
        }
    }

    /// Take a page out, as when its plugin stops. Its place in the saved
    /// order stays, so it comes back there. Returns whether it was there.
    pub(crate) fn unregister(&mut self, id: &str) -> bool {
        let before = self.pages.len();
        self.pages.retain(|page| page.id != id);
        self.pages.len() != before
    }

    pub(crate) fn page(&self, id: &str) -> Option<&Page> {
        self.pages.iter().find(|page| page.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noura_s_pages_take_the_legacy_order_whichever_arrives_first() {
        let mut rail = Rail::default();
        for (id, title) in [
            ("plugin:projects:projects", "Projects"),
            ("plugin:hello:hello", "Hello"),
            ("plugin:graph:graph", "Graph"),
            ("plugin:calendar:calendar", "Calendar"),
            ("plugin:orbs:orbs", "Orbs"),
            ("plugin:tasks:tasks", "Tasks"),
            ("plugin:chat:chat", "Chat"),
        ] {
            rail.register(id, title);
        }
        let titles: Vec<&str> = rail
            .ordered()
            .iter()
            .map(|page| page.title.as_str())
            .collect();
        assert_eq!(
            titles,
            [
                "Files", "Chat", "Orbs", "Tasks", "Calendar", "Projects", "Graph", "Hello"
            ]
        );
    }

    #[test]
    fn other_pages_keep_their_places_whichever_arrives_first() {
        let titles = |arrivals: [(&str, &str); 3]| {
            let mut rail = Rail::default();
            for (id, title) in arrivals {
                rail.register(id, title);
            }
            rail.ordered()
                .iter()
                .map(|page| page.title.clone())
                .collect::<Vec<_>>()
        };
        let water = ("plugin:water:water", "Water");
        let habits = ("plugin:habits:habits", "habits");
        let chat = ("plugin:chat:chat", "Chat");
        let expected = ["Files", "Chat", "habits", "Water"];
        assert_eq!(titles([water, habits, chat]), expected);
        assert_eq!(titles([habits, chat, water]), expected);
    }
}
