//! Which of a plugin's pages someone looks at. A window reads a page from
//! its frame each time it draws it, so a page nobody read since the plugin
//! drew it last isn't on screen: it's closed, in a background tab, or in a
//! window that's covered. When files change, the plugin draws only the
//! pages on screen. It owes the others a draw, which they get once a
//! window reads them.

use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard},
};

use plugin_host::Surface;

use super::Wake;

/// The pages of one running plugin, shared by its thread, the service and
/// the frames windows draw from.
pub(super) struct Shown {
    wake: Option<Wake>,
    pages: Mutex<BTreeMap<String, Page>>,
    /// How long the plugin's thread worked on changes to the files.
    #[cfg(feature = "test-hooks")]
    worked: Mutex<std::time::Duration>,
}

#[derive(Default)]
struct Page {
    /// A window read the page since the plugin drew it last.
    read: bool,
    /// Files changed since the plugin drew the page last.
    owed: bool,
    #[cfg(feature = "test-hooks")]
    draws: u64,
}

impl Shown {
    pub(super) fn new(wake: Option<Wake>) -> Self {
        Self {
            wake,
            pages: Mutex::default(),
            #[cfg(feature = "test-hooks")]
            worked: Mutex::default(),
        }
    }

    fn pages(&self) -> MutexGuard<'_, BTreeMap<String, Page>> {
        self.pages.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// A window draws `page`. When the page is owed a draw, the windows
    /// wake so the service has the plugin draw it.
    pub(super) fn read(&self, page: &str) {
        let wakes = {
            let mut pages = self.pages();
            let page = match pages.get_mut(page) {
                Some(page) => page,
                None => pages.entry(page.to_owned()).or_default(),
            };
            !std::mem::replace(&mut page.read, true) && page.owed
        };
        if wakes && let Some(wake) = &self.wake {
            wake();
        }
    }

    /// Whether a page on screen is owed a draw.
    pub(super) fn wants_draw(&self) -> bool {
        self.pages().values().any(|page| page.read && page.owed)
    }

    /// The plugin is about to draw `surfaces`. Returns the ones to draw:
    /// all of them, or without the pages nobody looks at when only
    /// `files_changed`.
    pub(super) fn drawing(&self, surfaces: Vec<Surface>, files_changed: bool) -> Vec<Surface> {
        let mut pages = self.pages();
        let mut known = std::mem::take(&mut *pages);
        surfaces
            .into_iter()
            .filter(|surface| {
                let Surface::Page(id) = surface else {
                    return true;
                };
                let mut page = known.remove(id).unwrap_or_default();
                let draws = page.read || !files_changed;
                page.owed = !draws;
                page.read = false;
                #[cfg(feature = "test-hooks")]
                {
                    page.draws += u64::from(draws);
                }
                pages.insert(id.clone(), page);
                draws
            })
            .collect()
    }

    /// Note that the plugin's thread worked `took` on a change to the
    /// files.
    #[cfg(feature = "test-hooks")]
    pub(super) fn worked(&self, took: std::time::Duration) {
        *self.worked.lock().unwrap() += took;
    }

    /// How many times the plugin drew `page`, and how long it worked on
    /// changes to the files.
    #[cfg(feature = "test-hooks")]
    pub(super) fn draws(&self, page: &str) -> (u64, std::time::Duration) {
        let draws = self.pages().get(page).map_or(0, |page| page.draws);
        (draws, *self.worked.lock().unwrap())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::*;

    fn surfaces() -> Vec<Surface> {
        vec![
            Surface::Page("page".to_owned()),
            Surface::Sidebar("page".to_owned()),
            // A page in Settings, such as Dictation's, always draws.
            Surface::Settings,
        ]
    }

    #[test]
    fn a_page_nobody_looks_at_waits_for_someone_to() {
        let woken = Arc::new(AtomicUsize::new(0));
        let wakes = woken.clone();
        let shown = Shown::new(Some(Arc::new(move || {
            wakes.fetch_add(1, Ordering::Relaxed);
        })));
        assert_eq!(shown.drawing(surfaces(), false), surfaces());

        // On screen, it draws again with each change.
        shown.read("page");
        assert_eq!(shown.drawing(surfaces(), true), surfaces());
        assert!(!shown.wants_draw());

        // Nobody read it since, so only the sidebar draws.
        for _ in 0..3 {
            assert_eq!(shown.drawing(surfaces(), true), surfaces()[1..]);
        }
        assert!(!shown.wants_draw());
        assert_eq!(woken.load(Ordering::Relaxed), 0);

        // The first look wakes the windows, once.
        shown.read("page");
        shown.read("page");
        assert!(shown.wants_draw());
        assert_eq!(woken.load(Ordering::Relaxed), 1);
        assert_eq!(shown.drawing(surfaces(), true), surfaces());
        assert!(!shown.wants_draw());
    }

    #[test]
    fn a_page_the_plugin_no_longer_has_is_owed_nothing() {
        let shown = Shown::new(None);
        shown.drawing(surfaces(), true);
        shown.read("page");
        assert!(shown.wants_draw());
        assert!(shown.drawing(Vec::new(), true).is_empty());
        assert!(!shown.wants_draw());
    }
}
