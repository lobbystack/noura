//! A run's browser as its pane sees it (ticket 14): the newest
//! screencast frame, the page's address, who drives the browser, the
//! Orb's cursor, and the sign-in or payment wait. The pane is a kernel
//! part a plugin places with `host(browser-pane(run))`; frames and input
//! go between `app-core` and `app-ui` and never through a plugin.
//!
//! [`PaneController`] gives the kernel a run's pane; the real one wraps
//! the run's `OrlBrowser`, and tests give a fake that sends numbered
//! frames and records input.

use std::fmt;
use std::sync::Arc;
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use std::sync::Mutex;

use super::{Ai, lock};

/// Who drives a run's browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserControl {
    /// The Orb's browser tools act.
    Orb,
    /// You took over the pane; the Orb's browser calls wait.
    You,
}

/// One screencast frame of a run's browser.
#[derive(Clone, PartialEq)]
pub struct PaneFrame {
    /// Counts up with each frame.
    pub seq: u64,
    /// The image, as JPEG.
    pub jpeg: Arc<Vec<u8>>,
    /// The viewport in CSS pixels.
    pub viewport_width: f64,
    pub viewport_height: f64,
    /// The page's address when the frame arrived.
    pub address: String,
    /// Where the Orb's last mouse event went, in CSS pixels of the viewport.
    pub cursor: Option<(f64, f64)>,
    pub control: BrowserControl,
}

impl fmt::Debug for PaneFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaneFrame")
            .field("seq", &self.seq)
            .field("jpeg_bytes", &self.jpeg.len())
            .field("viewport_width", &self.viewport_width)
            .field("viewport_height", &self.viewport_height)
            .field("address", &self.address)
            .field("cursor", &self.cursor)
            .field("control", &self.control)
            .finish()
    }
}

/// What a pane shows now.
#[derive(Debug, Clone)]
pub struct PaneSnapshot {
    pub address: String,
    pub control: BrowserControl,
    pub cursor: Option<(f64, f64)>,
    pub frame: Option<PaneFrame>,
}

/// A button as input events carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneButton {
    Left,
    Middle,
    Right,
}

/// What kind of mouse event it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneMouse {
    Pressed,
    Released,
    Moved,
}

/// What kind of key event it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneKey {
    /// A key press that types its text.
    Down,
    /// A key press that types nothing, such as an arrow key.
    RawDown,
    Up,
    /// Text only, as an input method sends it.
    Char,
}

/// One input event for the browser, in CSS pixels of the viewport.
#[derive(Debug, Clone, PartialEq)]
pub enum PaneInput {
    Mouse {
        kind: PaneMouse,
        x: f64,
        y: f64,
        button: PaneButton,
        clicks: u32,
        modifiers: u8,
    },
    Wheel {
        x: f64,
        y: f64,
        delta_x: f64,
        delta_y: f64,
        modifiers: u8,
    },
    Key {
        kind: PaneKey,
        key: String,
        code: String,
        text: Option<String>,
        key_code: u32,
        modifiers: u8,
    },
    Text(String),
}

/// One run's browser pane, as the kernel's controller serves it.
pub trait PaneSession: Send + Sync {
    /// The newest frame and where the browser is now.
    fn snapshot(&self) -> PaneSnapshot;
    /// Gives you the mouse and keyboard; the Orb's browser calls wait.
    fn take_over(&self) -> Result<(), String>;
    /// Hands control back to the Orb.
    fn done(&self);
    /// Sends your input to the page while you have control.
    fn input(&self, input: PaneInput) -> Result<(), String>;
}

/// Serves the panes of runs. The real controller wraps each run's
/// `OrbBrowser`; tests give a fake.
pub trait PaneController: Send + Sync {
    /// The pane of the run `run`, or none when the run has no browser.
    fn session(&self, run: &str) -> Option<Arc<dyn PaneSession>>;
}

/// A sign-in or payment wait as the pane names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserWait {
    /// The site to finish on: its registrable domain.
    pub host: String,
    /// A payment field waits, rather than a sign-in.
    pub pays: bool,
}

/// The page ID of a run's browser pane opened larger, in its own tab.
pub fn page_id(run: &str) -> String {
    format!("browser-pane:{run}")
}

/// A run's browser pane: the pane's part of the run view.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowserPane {
    pub run: String,
    /// The Orb's ID.
    pub orb: String,
    /// The Orb's name, for the cursor and the pane's accessible name.
    pub orb_name: String,
    /// The Orb's emoji or letters and color, for the cursor and the ring.
    pub orb_avatar: crate::PluginAvatar,
    pub address: String,
    pub control: BrowserControl,
    pub frame: Option<PaneFrame>,
    /// Where the Orb's cursor is, in CSS pixels of the viewport.
    pub cursor: Option<(f64, f64)>,
    /// The sign-in or payment the run waits for, when one does.
    pub wait: Option<BrowserWait>,
}

impl BrowserPane {
    /// The title of the wait: "Sign in to example.com" or "Pay on
    /// example.com".
    pub fn wait_title(&self) -> Option<String> {
        self.wait.as_ref().map(|wait| {
            if wait.pays {
                format!("Pay on {}", wait.host)
            } else {
                format!("Sign in to {}", wait.host)
            }
        })
    }

    /// The wait's button: "Pay" or "Sign in".
    pub fn wait_action(&self) -> Option<&'static str> {
        self.wait
            .as_ref()
            .map(|wait| if wait.pays { "Pay" } else { "Sign in" })
    }
}

impl Ai {
    /// The Orb that runs `run`, for the pane's cursor and accessible name.
    pub(crate) fn orb_badge(&self, run: &str) -> super::waiting::OrbBadge {
        let orb_id = lock(&self.state)
            .runs
            .get(run)
            .and_then(|known| known.orb.as_ref().map(|job| job.orb_id.clone()));
        if let Some(orb_id) = orb_id
            && let Some(orb) = self
                .engine()
                .ok()
                .and_then(|engine| super::orbs::read(&engine, &orb_id).ok())
        {
            return super::waiting::OrbBadge::new(
                &orb.id,
                &orb.title,
                orb.avatar.as_deref(),
                orb.color.as_deref(),
            );
        }
        super::waiting::OrbBadge::new(workspace_format::orb::DEFAULT_ORB_ID, "Noura", None, None)
    }

    /// Add a browser wait for a test.
    #[cfg(all(
        feature = "test-hooks",
        not(any(target_os = "ios", target_os = "android"))
    ))]
    pub(crate) fn add_test_browser_wait(&self, wait: crate::AiBrowserWait) {
        lock(&self.test_browser_waits).push(wait);
    }

    /// Serve panes from `controller` from now on, for tests.
    #[cfg(all(
        feature = "test-hooks",
        not(any(target_os = "ios", target_os = "android"))
    ))]
    pub(crate) fn set_pane_controller(&self, controller: Arc<dyn PaneController>) {
        *lock(&self.pane_controller) = Some(controller);
        lock(&self.pane_sessions).clear();
    }

    /// The pane of the run `run`, or none when it has no browser.
    pub(crate) fn pane_session(&self, run: &str) -> Option<Arc<dyn PaneSession>> {
        let controller = lock(&self.pane_controller).clone();
        if let Some(controller) = controller {
            return controller.session(run);
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        {
            let browser = self.browsers.run(run)?.browser.clone()?;
            if let Some(session) = lock(&self.pane_sessions).get(run) {
                return Some(session.clone());
            }
            let runtime = self.commands.runtime().handle().clone();
            let session: Arc<dyn PaneSession> =
                Arc::new(real::OrbPaneSession::start(browser, runtime));
            lock(&self.pane_sessions).insert(run.to_owned(), session.clone());
            Some(session)
        }
        #[cfg(any(target_os = "ios", target_os = "android"))]
        {
            let _ = run;
            None
        }
    }

    /// The pane session of the run `run`, if it has one.
    pub(crate) fn pane(&self, run: &str) -> Option<Arc<dyn PaneSession>> {
        self.pane_session(run)
    }

    /// Forgets the pane of the run `run`, when its run ends.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn close_pane(&self, run: &str) {
        lock(&self.pane_sessions).remove(run);
    }

    /// The sign-in or payment the run `run` waits for.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(crate) fn browser_wait_for(&self, run: &str) -> Option<BrowserWait> {
        self.browser_waits()
            .into_iter()
            .find(|wait| wait.run == run)
            .map(|wait| BrowserWait {
                host: wait.site,
                pays: wait.pays,
            })
    }

    /// A phone has no browser pane.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    pub(crate) fn browser_wait_for(&self, _run: &str) -> Option<BrowserWait> {
        None
    }

    /// A phone has no browser wait to finish.
    #[cfg(any(target_os = "ios", target_os = "android"))]
    pub(crate) fn finish_browser_wait(&self, _run: &str) {}
}

// ---- The real controller, over each run's OrbBrowser ----------------------

#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod real {
    use super::*;
    use orb_runtime::browser::{
        Control, Frame, Input, KeyKind, LiveOptions, Modifiers, MouseButton, MouseKind, OrbBrowser,
        Takeover,
    };

    struct Latest {
        seq: u64,
        frame: Option<PaneFrame>,
        address: String,
        cursor: Option<(f64, f64)>,
    }

    /// One run's browser, streamed by `LiveView` and controlled by a
    /// `Takeover` while you drive it.
    pub(super) struct OrbPaneSession {
        browser: Arc<OrbBrowser>,
        runtime: tokio::runtime::Handle,
        latest: Arc<Mutex<Latest>>,
        takeover: Mutex<Option<Takeover>>,
        _stream: tokio::task::JoinHandle<()>,
    }

    impl OrbPaneSession {
        pub(super) fn start(browser: Arc<OrbBrowser>, runtime: tokio::runtime::Handle) -> Self {
            let latest = Arc::new(Mutex::new(Latest {
                seq: 0,
                frame: None,
                address: String::new(),
                cursor: None,
            }));
            let seen = latest.clone();
            let watched = browser.clone();
            let stream = runtime.spawn(async move {
                let Ok(mut view) = watched.live_view(LiveOptions::default()).await else {
                    return;
                };
                while let Some(frame) = view.next_frame().await {
                    let mut latest = lock(&seen);
                    latest.seq += 1;
                    let pane = PaneFrame {
                        seq: latest.seq,
                        jpeg: frame.jpeg.clone(),
                        viewport_width: frame.viewport_width,
                        viewport_height: frame.viewport_height,
                        address: frame.address.clone(),
                        cursor: frame.orb_cursor,
                        control: control_of(frame.control),
                    };
                    latest.address = frame.address;
                    latest.cursor = frame.orb_cursor;
                    latest.frame = Some(pane);
                }
            });
            Self {
                browser,
                runtime,
                latest,
                takeover: Mutex::new(None),
                _stream: stream,
            }
        }
    }

    fn control_of(control: Control) -> BrowserControl {
        match control {
            Control::Orb => BrowserControl::Orb,
            Control::You => BrowserControl::You,
        }
    }

    fn input_of(input: PaneInput) -> Input {
        match input {
            PaneInput::Mouse {
                kind,
                x,
                y,
                button,
                clicks,
                modifiers,
            } => Input::Mouse {
                kind: match kind {
                    PaneMouse::Pressed => MouseKind::Pressed,
                    PaneMouse::Released => MouseKind::Released,
                    PaneMouse::Moved => MouseKind::Moved,
                },
                x,
                y,
                button: match button {
                    PaneButton::Left => MouseButton::Left,
                    PaneButton::Middle => MouseButton::Middle,
                    PaneButton::Right => MouseButton::Right,
                },
                clicks,
                modifiers: Modifiers(modifiers),
            },
            PaneInput::Wheel {
                x,
                y,
                delta_x,
                delta_y,
                modifiers,
            } => Input::Wheel {
                x,
                y,
                delta_x,
                delta_y,
                modifiers: Modifiers(modifiers),
            },
            PaneInput::Key {
                kind,
                key,
                code,
                text,
                key_code,
                modifiers,
            } => Input::Key {
                kind: match kind {
                    PaneKey::Down => KeyKind::Down,
                    PaneKey::RawDown => KeyKind::RawDown,
                    PaneKey::Up => KeyKind::Up,
                    PaneKey::Char => KeyKind::Char,
                },
                key,
                code,
                text,
                key_code,
                modifiers: Modifiers(modifiers),
            },
            PaneInput::Text(text) => Input::Text(text),
        }
    }

    impl PaneSession for OrbPaneSession {
        fn snapshot(&self) -> PaneSnapshot {
            let latest = lock(&self.latest);
            PaneSnapshot {
                address: latest.address.clone(),
                control: control_of(self.browser.control()),
                cursor: latest.cursor,
                frame: latest.frame.clone(),
            }
        }

        fn take_over(&self) -> Result<(), String> {
            let mut held = lock(&self.takeover);
            if held.is_some() {
                return Ok(());
            }
            let takeover = self
                .browser
                .take_over()
                .map_err(|error| error.to_string())?;
            *held = Some(takeover);
            Ok(())
        }

        fn done(&self) {
            let held = lock(&self.takeover).take();
            drop(held);
        }

        fn input(&self, input: PaneInput) -> Result<(), String> {
            let input = input_of(input);
            let held = lock(&self.takeover);
            let Some(takeover) = held.as_ref() else {
                return Err("Take over before you use the browser.".to_owned());
            };
            self.runtime
                .block_on(takeover.input(input))
                .map_err(|error| error.to_string())
        }
    }

    /// A frame's control mapped for tests that need the public name.
    #[allow(dead_code)]
    fn _frame_control(frame: &Frame) -> BrowserControl {
        control_of(frame.control)
    }
}
