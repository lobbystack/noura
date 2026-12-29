//! The recording window on Linux: a layer-shell surface where the desktop
//! has one, or else an X11 window, which a Wayland desktop may show too.
//! Without either, a recording has its sounds only.

use std::sync::OnceLock;

use app_ui::recording_canvas::Bitmap;
use app_ui::recording_pill::Edge;

use super::{Window, wayland::WaylandWindow, x11::X11Window};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Wayland,
    X11,
    None,
}

/// What this session has. It can't change while Noura runs.
fn kind() -> Kind {
    static KIND: OnceLock<Kind> = OnceLock::new();
    *KIND.get_or_init(|| {
        if WaylandWindow::available() {
            Kind::Wayland
        } else if X11Window::available() {
            Kind::X11
        } else {
            Kind::None
        }
    })
}

pub fn available() -> bool {
    kind() != Kind::None
}

pub enum SystemWindow {
    Wayland(Box<WaylandWindow>),
    X11(Box<X11Window>),
}

impl Window for SystemWindow {
    fn open(edge: Edge) -> Option<Self> {
        match kind() {
            Kind::Wayland => WaylandWindow::open(edge).map(|w| Self::Wayland(Box::new(w))),
            Kind::X11 => X11Window::open(edge).map(|w| Self::X11(Box::new(w))),
            Kind::None => None,
        }
    }

    fn scale(&self) -> f32 {
        match self {
            Self::Wayland(window) => window.scale(),
            Self::X11(window) => window.scale(),
        }
    }

    fn put(&mut self, bitmap: &Bitmap) {
        match self {
            Self::Wayland(window) => window.put(bitmap),
            Self::X11(window) => window.put(bitmap),
        }
    }

    fn check(&mut self) -> bool {
        match self {
            Self::Wayland(window) => window.check(),
            Self::X11(window) => window.check(),
        }
    }

    /// AT-SPI has no way to speak for a window without an accessibility
    /// tree, so a screen reader hears the sounds only.
    fn announce(&mut self, _: &str) {}
}
