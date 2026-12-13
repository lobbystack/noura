//! The browser controller's public types.

use std::fmt;
use std::path::PathBuf;

use crate::browser::urls::Blocked;

/// A tab of an Orb's browser. The number stays the same when Chrome
/// restarts and the tab reopens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TabId(pub u32);

impl fmt::Display for TabId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tab {}", self.0)
    }
}

/// An open tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    /// The tab the live view shows and the model's calls default to.
    pub active: bool,
}

/// Who drives the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// The Orb's browser calls run.
    Orb,
    /// You took over in the live view; the Orb's calls wait.
    You,
}

/// Why Chrome started again and reloaded the open tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reload {
    /// Chrome stopped on its own.
    Crashed,
    /// Chrome closed after 5 idle minutes.
    Idle,
}

/// Something the run's next browser call should tell the model, in the
/// order it happened. [`super::OrbBrowser::take_notes`] drains them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// Chrome started again with the same profile, and the open tabs
    /// reloaded; anything typed into a page is gone.
    Reloaded { reason: Reload },
    /// A download finished in the run's scratch folder.
    DownloadFinished { path: PathBuf, bytes: u64 },
    /// A download stopped before it finished.
    DownloadCancelled { name: String, reason: String },
    /// A page went somewhere an Orb's browser doesn't show, and went back
    /// to `about:blank`.
    Blocked { url: String, reason: Blocked },
    /// A page opened a tab of its own.
    TabOpened { tab: TabId, url: String },
}

impl Note {
    /// One line for the model.
    pub fn text(&self) -> String {
        match self {
            Self::Reloaded {
                reason: Reload::Crashed,
            } => "The browser stopped and started again; the open pages reloaded.".into(),
            Self::Reloaded {
                reason: Reload::Idle,
            } => "The browser had closed while idle; the open pages reloaded.".into(),
            Self::DownloadFinished { path, bytes } => {
                format!("Downloaded {} ({bytes} bytes).", path.display())
            }
            Self::DownloadCancelled { name, reason } => {
                format!("The download of {name} stopped: {reason}.")
            }
            Self::Blocked { url, reason } => format!("Blocked {url}: it {}.", reason.reason()),
            Self::TabOpened { tab, url } => format!("The page opened {tab}: {url}"),
        }
    }
}

/// What the browser tells the pane, the relay and the run blobs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowserEvent {
    /// Chrome started.
    Started { pid: u32 },
    /// Chrome closed: idle, a new run, an import, or [`super::OrbBrowser::close`].
    Closed,
    /// Chrome stopped on its own. The next call starts it again.
    Crashed,
    /// Cookies a top-level page on `host` sees changed after a form on it
    /// was submitted, so ticket 30 can export the sign-ins again.
    CookiesChanged { host: String },
    /// A download started, finished or stopped.
    Download(Download),
    /// Who drives the browser changed.
    Control(Control),
    /// A tab opened, closed, moved to another address or became active.
    Tabs,
}

/// A download's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub name: String,
    pub url: String,
    pub state: DownloadState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadState {
    Started,
    Finished { path: PathBuf, bytes: u64 },
    Cancelled { reason: String },
}

/// Modifier keys held during an input event, as CDP numbers them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers(pub u8);

impl Modifiers {
    pub const NONE: Self = Self(0);
    pub const ALT: Self = Self(1);
    pub const CTRL: Self = Self(2);
    pub const META: Self = Self(4);
    pub const SHIFT: Self = Self(8);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    None,
    Left,
    Middle,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Pressed,
    Released,
    Moved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// A key press that also types its `text`.
    Down,
    /// A key press that types nothing, such as an arrow key.
    RawDown,
    Up,
    /// Text only, as an input method sends it.
    Char,
}

/// One input event, in CSS pixels of the page's viewport. A live view
/// frame gives the viewport's size in CSS pixels, so the pane maps a point
/// in the image by the ratio of the two.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    Mouse {
        kind: MouseKind,
        x: f64,
        y: f64,
        button: MouseButton,
        clicks: u32,
        modifiers: Modifiers,
    },
    Wheel {
        x: f64,
        y: f64,
        delta_x: f64,
        delta_y: f64,
        modifiers: Modifiers,
    },
    Key {
        kind: KeyKind,
        /// The DOM `key` value, such as `Enter` or `a`.
        key: String,
        /// The DOM `code` value, such as `Enter` or `KeyA`.
        code: String,
        text: Option<String>,
        /// The Windows virtual key code, which Chrome needs for keys such
        /// as Enter and Backspace to act.
        key_code: u32,
        modifiers: Modifiers,
    },
    /// Text inserted at the caret, as a paste or an input method would.
    Text(String),
}

impl Input {
    /// A left click at a point.
    pub fn click(x: f64, y: f64) -> [Self; 2] {
        let press = |kind| Self::Mouse {
            kind,
            x,
            y,
            button: MouseButton::Left,
            clicks: 1,
            modifiers: Modifiers::NONE,
        };
        [press(MouseKind::Pressed), press(MouseKind::Released)]
    }

    /// Enter, down and up.
    pub fn enter() -> [Self; 2] {
        let key = |kind, text: Option<&str>| Self::Key {
            kind,
            key: "Enter".into(),
            code: "Enter".into(),
            text: text.map(str::to_owned),
            key_code: 13,
            modifiers: Modifiers::NONE,
        };
        [key(KeyKind::Down, Some("\r")), key(KeyKind::Up, None)]
    }
}
