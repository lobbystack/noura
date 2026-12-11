//! The design tokens the editor reads: space, type, corner radii, washes and
//! the overlay scrollbar. Cut down from Lockbook's `style` module to what the
//! editor uses.

use egui::{FontFamily, FontId, Sense};

pub use crate::palette::{Theme, ThemeExt};

pub mod overlay_scroll;

/// Toward `neutral_fg` on hover (rows / quiet on primary bg).
pub const FG_HOVER: f32 = Theme::HOVER_WASH;
/// Toward `neutral_fg` while pressed.
pub const FG_PRESS: f32 = Theme::PRESS_WASH;

/// Hover fade-in.
pub const HOVER_ANIM_SECS: f32 = 0.20;

/// Corner radius steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Radius {
    /// 4 pt — swatches, tight chips, dense chrome.
    Sm,
    /// 8 pt — buttons, fields, rows.
    Control,
    /// 12 pt — sheets, large panels.
    Surface,
}

impl Radius {
    pub const fn pts(self) -> u8 {
        match self {
            Radius::Sm => 4,
            Radius::Control => 8,
            Radius::Surface => 12,
        }
    }

    pub fn corner(self) -> egui::CornerRadius {
        egui::CornerRadius::same(self.pts())
    }
}

/// Ordered space steps. Values are points (logical px).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Space {
    /// 2 pt
    Xxs,
    /// 5 pt
    Xs,
    /// 10 pt
    Sm,
    /// 15 pt
    Md,
    /// 25 pt
    Lg,
    /// 40 pt
    Xl,
}

impl Space {
    pub const fn pts(self) -> f32 {
        match self {
            Space::Xxs => 2.0,
            Space::Xs => 5.0,
            Space::Sm => 10.0,
            Space::Md => 15.0,
            Space::Lg => 25.0,
            Space::Xl => 40.0,
        }
    }
}

/// Named type roles: 22 title, 16 heading, 14 body, 12 mono.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TypeRole {
    Title,
    Heading,
    Body,
    Mono,
}

impl TypeRole {
    pub const fn size(self) -> f32 {
        match self {
            TypeRole::Title => 22.0,
            TypeRole::Heading => 16.0,
            TypeRole::Body => 14.0,
            TypeRole::Mono => 12.0,
        }
    }

    /// Line box (em × 1.4).
    pub const fn line_height(self) -> f32 {
        self.size() * 1.4
    }

    pub const fn family(self) -> FontFamily {
        match self {
            TypeRole::Mono => FontFamily::Monospace,
            _ => FontFamily::Proportional,
        }
    }

    pub fn font_id(self) -> FontId {
        FontId::new(self.size(), self.family())
    }
}

/// Tracking, in em, for text `points` high. Body sizes keep the font's own
/// spacing; display sizes tighten as they grow, since letters drawn large
/// read too far apart. The curve is Inter's dynamic metrics
/// (<https://rsms.me/inter/dynmetrics/>), which suits a grotesk like
/// Public Sans.
pub fn tracking(points: f32) -> f32 {
    if points < 18.0 {
        0.0
    } else {
        -0.0223 + 0.185 * (-0.1745 * points).exp()
    }
}

pub fn sense_click() -> Sense {
    Sense::CLICK
}
