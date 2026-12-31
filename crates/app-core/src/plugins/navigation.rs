//! What a running plugin asks the window you acted in to show, Settings
//! included, or move to the trash, and the clock it reads. A plugin's
//! request waits here until that window polls, and only a call that
//! answers something you did may make one: an event in one of the
//! plugin's views or panels, a command you ran from the command palette,
//! or a kernel event, whose request goes to the window you used last. Such a call runs on the plugin's own thread, so a call
//! into the plugin from another thread, such as another plugin's command
//! call or a tool call, opens nothing even while one waits its turn.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    thread::{self, ThreadId},
};

use plugin_host::{
    ClockReading, DeviceClock, DeviceLocale, Navigation, Placement, ServiceError, SettingsSection,
};

use super::ticks::Written;
use crate::{
    EntryMove, LanguageChoice, OpenAs, System,
    session::WindowKey,
    settings::{AI_OF, SPEECH_OF, settings_section},
};

/// Something a plugin asked a window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Opening {
    /// Open the object with this stable ID in the note editor.
    Object { id: String, how: OpenAs },
    /// Open the file at this workspace-relative path in the editor.
    Path { path: String, how: OpenAs },
    /// Open this address in the computer's default browser.
    Url(String),
    /// Show the rail page with this ID.
    Page(String),
    /// Move the object with this stable ID to the trash.
    Trash(String),
    /// Open Settings on the section with this ID, which may be a plugin's
    /// own page.
    Settings(String),
    /// Offer to undo what the plugin wrote when you checked the box of the
    /// item with this node ID.
    Ticked { item: String, written: Vec<Written> },
    /// Say that what you did completed or skipped a date of a repeating
    /// task, and offer to undo what was written for it. `page` is the rail
    /// page you did it on, or none for a properties panel.
    Repeated {
        page: Option<String>,
        written: Vec<Written>,
    },
    /// Say that what you did changed the dates of a repeating event, and
    /// offer to undo what was written for it, on the rail page with this ID.
    /// `deleted` says that you pressed Delete, which may end the series
    /// early as well as take one date out.
    DatesChanged {
        page: String,
        written: Vec<Written>,
        deleted: bool,
    },
    /// Offer ⌘Z for the same, and say nothing: the plugin still asks which
    /// other dates it's for.
    DatesWaiting { page: String, written: Vec<Written> },
    /// That question closed, and its answer wrote `written`: say what it all
    /// did, unless `quiet`, since what you did next has its own notice.
    DatesSettled {
        page: String,
        written: Vec<Written>,
        quiet: bool,
    },
    /// Say that the text you `typed` wasn't saved, since the one you typed
    /// it over changed elsewhere, and offer to copy it.
    ChangedElsewhere { typed: String },
    /// Remember that the plugin saved the text you `typed` in the field
    /// `node` to the file of `object`.
    Saved {
        object: String,
        node: String,
        typed: String,
    },
    /// Say that the text you `typed` wasn't saved, since its plugin didn't
    /// take it in time, and offer to copy it.
    NotTaken { typed: String },
    /// Say that the plugin moved the entry you dropped, and offer to undo
    /// what it wrote for it, on the rail page with this ID.
    EntryMoved {
        page: String,
        moved: EntryMove,
        written: Vec<Written>,
    },
    /// Say why the entry you dropped stayed where it was.
    EntryStayed { title: String, why: Stayed },
}

/// Why a calendar entry you dropped stayed where it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stayed {
    /// It has another time than you saw, or it went away.
    ChangedElsewhere,
    /// The plugin couldn't save it.
    Failed,
}

/// The requests waiting for each window, oldest first.
pub(crate) type Openings = Arc<Mutex<Vec<(WindowKey, Opening)>>>;

/// Why a plugin's request outside a call that answers you opens nothing.
const REFUSED: &str = "Noura opens things only when you act.";

/// The file the text of each editable node comes from, by node ID, as one
/// running plugin said while it drew.
pub(crate) type LinkSources = Arc<Mutex<HashMap<String, String>>>;

/// The most nodes a plugin's links are kept for. A plugin that draws more
/// starts over, and draws the ones it shows again.
const MOST_SOURCES: usize = 1_000;

/// One running plugin's navigation service.
pub(crate) struct Navigator {
    /// The plugin's ID, whose own pages it may open.
    plugin: String,
    /// The window whose action the plugin's current call answers, if any,
    /// and the thread that call runs on.
    origin: Mutex<Option<(ThreadId, WindowKey)>>,
    /// The thread whose current call answers a kernel event, such as a
    /// shortcut press, which counts as something you did without a window.
    kernel: Mutex<Option<ThreadId>>,
    /// The thread whose current call answers an event on the plugin's own
    /// page in Settings.
    settings: Mutex<Option<ThreadId>>,
    openings: Openings,
    link_sources: LinkSources,
}

impl Navigator {
    pub(crate) fn new(plugin: &str, openings: Openings) -> Self {
        Self {
            plugin: plugin.to_owned(),
            origin: Mutex::new(None),
            kernel: Mutex::new(None),
            settings: Mutex::new(None),
            openings,
            link_sources: LinkSources::default(),
        }
    }

    /// Where the links in the plugin's editable texts start, shared with
    /// the app that draws them.
    pub(crate) fn link_sources(&self) -> LinkSources {
        self.link_sources.clone()
    }

    /// The files the plugin said its texts come from.
    pub(super) fn sources(&self) -> Vec<String> {
        let sources = self
            .link_sources
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        sources.values().cloned().collect()
    }

    /// Note that the plugin's next calls on this thread answer what you
    /// did in `window`, or nothing you did when `None`.
    pub(crate) fn set_origin(&self, window: Option<WindowKey>) {
        *self
            .origin
            .lock()
            .unwrap_or_else(|error| error.into_inner()) =
            window.map(|window| (thread::current().id(), window));
    }

    /// Note that the plugin's next calls on this thread answer a kernel
    /// event, or don't when `false`.
    pub(crate) fn set_kernel(&self, answering: bool) {
        *self
            .kernel
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = answering.then(|| thread::current().id());
    }

    /// Note that the plugin's next calls on this thread answer an event on
    /// its page in Settings, or don't when `false`.
    pub(crate) fn set_settings(&self, answering: bool) {
        *self
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = answering.then(|| thread::current().id());
    }

    /// Whether the call running on this thread answers something you did on
    /// the plugin's own page in Settings.
    pub(crate) fn answering_settings(&self) -> bool {
        *self
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            == Some(thread::current().id())
            && self.answering()
    }

    /// Whether the call running on this thread answers something you did:
    /// an action in a window or a kernel event.
    pub(crate) fn answering(&self) -> bool {
        let here = thread::current().id();
        let window = self
            .origin
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .is_some_and(|(thread, _)| thread == here);
        window
            || *self
                .kernel
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                == Some(here)
    }

    /// Ask the window you acted in for `opening`.
    pub(super) fn request(&self, opening: Opening) -> Result<(), ServiceError> {
        let refusal = match opening {
            Opening::Trash(_) => "Noura trashes things only when you act.",
            Opening::Object { .. }
            | Opening::Path { .. }
            | Opening::Url(_)
            | Opening::Page(_)
            | Opening::Settings(_)
            | Opening::Ticked { .. }
            | Opening::Repeated { .. }
            | Opening::DatesChanged { .. }
            | Opening::DatesWaiting { .. }
            | Opening::DatesSettled { .. }
            | Opening::ChangedElsewhere { .. }
            | Opening::Saved { .. }
            | Opening::NotTaken { .. }
            | Opening::EntryMoved { .. }
            | Opening::EntryStayed { .. } => REFUSED,
        };
        let origin = *self
            .origin
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let here = thread::current().id();
        // A kernel event, such as a shortcut press, came from no window:
        // what it opens shows in the window you used last.
        let kernel = *self
            .kernel
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            == Some(here);
        let Some(window) = origin
            .filter(|(thread, _)| *thread == here)
            .map(|(_, window)| window)
            .or(kernel.then_some(WindowKey::LAST_USED))
        else {
            return Err(ServiceError::Failed(refusal.to_owned()));
        };
        self.openings
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push((window, opening));
        Ok(())
    }
}

impl Navigation for Navigator {
    fn open_object(&self, id: &str, placement: Placement) -> Result<(), ServiceError> {
        let how = match placement {
            Placement::Preview => OpenAs::Preview,
            Placement::NewTab => OpenAs::Kept,
        };
        self.request(Opening::Object {
            id: id.to_owned(),
            how,
        })
    }

    fn open_path(&self, path: &str, placement: Placement) -> Result<(), ServiceError> {
        let how = match placement {
            Placement::Preview => OpenAs::Preview,
            Placement::NewTab => OpenAs::Kept,
        };
        if plugin_host::WorkspacePath::new(path).is_err() {
            return Err(ServiceError::InvalidPath(path.to_owned()));
        }
        self.request(Opening::Path {
            path: path.to_owned(),
            how,
        })
    }

    fn links_from(&self, node: &str, path: &str) -> Result<(), ServiceError> {
        if plugin_host::WorkspacePath::new(path).is_err() {
            return Err(ServiceError::InvalidPath(path.to_owned()));
        }
        let mut sources = self
            .link_sources
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if sources.len() >= MOST_SOURCES && !sources.contains_key(node) {
            sources.clear();
        }
        sources.insert(node.to_owned(), path.to_owned());
        Ok(())
    }

    fn open_url(&self, url: &str) -> Result<(), ServiceError> {
        let parsed = url::Url::parse(url).map_err(|_| ServiceError::InvalidPath(url.to_owned()))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(ServiceError::Failed(
                "Noura opens only web addresses.".to_owned(),
            ));
        }
        self.request(Opening::Url(url.to_owned()))
    }

    fn open_page(&self, page: &str) -> Result<(), ServiceError> {
        self.request(Opening::Page(super::page_id(&self.plugin, page)))
    }

    fn trash_object(&self, id: &str) -> Result<(), ServiceError> {
        self.request(Opening::Trash(id.to_owned()))
    }

    fn open_settings(&self, section: SettingsSection) -> Result<(), ServiceError> {
        let id = match section {
            // The AI settings and the speech models show on the page of each
            // plugin that uses them, so the one that asks opens its own.
            SettingsSection::Ai => format!("{AI_OF}{}", self.plugin),
            SettingsSection::Speech => format!("{SPEECH_OF}{}", self.plugin),
            SettingsSection::Plugins => settings_section::PLUGINS.to_owned(),
            SettingsSection::Sync => settings_section::SYNC.to_owned(),
        };
        self.request(Opening::Settings(id))
    }
}

/// The clock plugins read: this computer's, or the one a test passes as
/// its system.
pub(crate) struct SystemClock(pub(crate) Arc<dyn System>);

impl DeviceClock for SystemClock {
    fn now(&self) -> ClockReading {
        ClockReading::at(self.0.now(), &self.0.time_zone())
    }
}

/// The active display locale plugins read: the explicit language choice in
/// `preferences.json` when set, otherwise the system locale falling back to
/// `"en-US"`.
pub(crate) struct SystemLocale {
    pub(crate) system: Arc<dyn System>,
    pub(crate) language: Arc<std::sync::RwLock<LanguageChoice>>,
}

impl DeviceLocale for SystemLocale {
    fn current(&self) -> String {
        let choice = *self
            .language
            .read()
            .unwrap_or_else(|error| error.into_inner());
        crate::i18n::effective_locale(choice, self.system.locale().as_deref())
    }

    fn message(&self, english: &str) -> String {
        crate::i18n::Lang::from_tag(&self.current())
            .message(english)
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(answer: Result<(), ServiceError>) -> bool {
        matches!(answer, Err(ServiceError::Failed(message)) if message == REFUSED)
    }

    #[test]
    fn only_the_call_that_answers_you_opens_and_only_in_your_window() {
        let openings = Openings::default();
        let navigator = Arc::new(Navigator::new("probe", openings.clone()));
        let window = WindowKey::nth(7);

        // Outside a call that answers something you did, such as while a
        // view draws, nothing opens.
        assert!(refused(navigator.open_page("events")));
        navigator.set_origin(Some(window));
        // A call into the plugin from another thread, such as another
        // plugin's command call that runs first, opens nothing.
        let elsewhere = Arc::clone(&navigator);
        let answer = std::thread::spawn(move || {
            elsewhere.open_object("task_01jbcdefghjkmnpqrstvwxyz0a", Placement::Preview)
        })
        .join()
        .unwrap();
        assert!(refused(answer));
        navigator.open_page("events").unwrap();
        navigator.open_settings(SettingsSection::Ai).unwrap();
        navigator.set_origin(None);
        assert!(refused(navigator.open_page("events")));
        assert!(refused(navigator.open_settings(SettingsSection::Plugins)));

        assert_eq!(
            *openings.lock().unwrap(),
            [
                (window, Opening::Page("plugin:probe:events".to_owned())),
                (window, Opening::Settings("ai-providers:probe".to_owned())),
            ]
        );
    }
}
