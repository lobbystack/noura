use egui::{
    Color32, Id, Stroke, Visuals,
    style::{self},
};

/// Colors the editor draws with for one appearance (light or dark).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorTheme {
    pub dark_mode: bool,
    pub background: Color32,
    pub foreground: Color32,
    pub muted_foreground: Color32,
    pub muted: Color32,
    pub popover: Color32,
    pub border: Color32,
    pub brand: Color32,
    pub brand_soft: Color32,
    /// Fill painted behind selected text (stronger than `brand_soft` so
    /// selections read clearly on both page and code block surfaces).
    pub selection_bg: Color32,
    pub destructive: Color32,
}

impl Default for EditorTheme {
    fn default() -> Self {
        Self::light()
    }
}

impl EditorTheme {
    pub const fn light() -> Self {
        Self {
            dark_mode: false,
            background: Color32::from_rgb(0xff, 0xff, 0xff),
            foreground: Color32::from_rgb(0x21, 0x1d, 0x1d),
            muted_foreground: Color32::from_rgb(0x63, 0x61, 0x61),
            muted: Color32::from_rgb(0xf4, 0xf4, 0xf7),
            popover: Color32::from_rgb(0xf7, 0xf7, 0xfa),
            border: Color32::from_rgba_unmultiplied_const(0x21, 0x1d, 0x1d, 20),
            brand: Color32::from_rgb(0x66, 0x63, 0xd8),
            brand_soft: Color32::from_rgba_unmultiplied_const(0x66, 0x63, 0xd8, 26),
            selection_bg: Color32::from_rgba_unmultiplied_const(0x66, 0x63, 0xd8, 61),
            destructive: Color32::from_rgb(0xd9, 0x2d, 0x20),
        }
    }

    pub const fn dark() -> Self {
        Self {
            dark_mode: true,
            background: Color32::from_rgb(0x0b, 0x0b, 0x0d),
            foreground: Color32::from_rgb(0xf6, 0xf7, 0xf4),
            muted_foreground: Color32::from_rgb(0xa8, 0xa5, 0xb5),
            muted: Color32::from_rgb(0x18, 0x18, 0x1d),
            popover: Color32::from_rgb(0x0f, 0x0f, 0x13),
            border: Color32::from_rgba_unmultiplied_const(0xff, 0xff, 0xff, 20),
            brand: Color32::from_rgb(0x93, 0x91, 0xfe),
            brand_soft: Color32::from_rgba_unmultiplied_const(0x93, 0x91, 0xfe, 36),
            selection_bg: Color32::from_rgba_unmultiplied_const(0x93, 0x91, 0xfe, 87),
            destructive: Color32::from_rgb(0xff, 0x6b, 0x6b),
        }
    }
}

fn editor_theme_id(dark_mode: bool) -> Id {
    if dark_mode {
        Id::unique("noura_editor_theme_dark")
    } else {
        Id::unique("noura_editor_theme_light")
    }
}

/// Sets the editor's colors for `theme.dark_mode` (light or dark appearance).
/// Calling it once for light and once for dark during setup lets the editor
/// follow live appearance changes automatically without modifying egui's global
/// `Visuals`.
pub fn set_theme(ctx: &egui::Context, theme: EditorTheme) {
    ctx.data_mut(|data| data.insert_temp(editor_theme_id(theme.dark_mode), theme));
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub current: Mode,

    pub dim: ThemeVariant,
    pub light_prefs: Preferences,

    pub bright: ThemeVariant,
    pub dark_prefs: Preferences,

    editor: EditorTheme,
}

#[derive(Clone, Copy)]
pub struct ThemeVariant {
    pub black: Color32,
    pub grey: Color32,
    pub red: Color32,
    pub green: Color32,
    pub yellow: Color32,
    pub blue: Color32,
    pub magenta: Color32,
    pub cyan: Color32,
    pub white: Color32,
}

#[derive(Clone, Copy)]
pub struct Preferences {
    pub primary: Palette,
    pub secondary: Palette,
    pub tertiary: Palette,
    pub quaternary: Palette,
}

impl Theme {
    pub fn prefs(&self) -> Preferences {
        match self.current {
            Mode::Light => self.light_prefs,
            Mode::Dark => self.dark_prefs,
        }
    }

    pub fn fg(&self) -> ThemeVariant {
        match self.current {
            Mode::Light => self.dim,
            Mode::Dark => self.bright,
        }
    }

    /// The surface tokens backing this theme.
    pub fn editor_theme(&self) -> EditorTheme {
        self.editor
    }

    /// Theme brand accent (caret, checkboxes, active emphasis).
    pub fn accent(&self) -> Color32 {
        self.editor.brand
    }

    /// Soft brand wash (active completion rows, toolbar toggles).
    pub fn accent_soft(&self) -> Color32 {
        self.editor.brand_soft
    }

    /// Dedicated text-selection highlight fill (distinct from `accent_soft`
    /// so selections stay crisp on page and code block surfaces).
    pub fn selection_bg(&self) -> Color32 {
        self.editor.selection_bg
    }

    /// Muted surface fill (code blocks, table headers, inline code pills).
    pub fn muted(&self) -> Color32 {
        self.editor.muted
    }

    /// Elevated popover surface fill (completion list, selection toolbar).
    pub fn popover(&self) -> Color32 {
        self.editor.popover
    }

    /// Hairline border stroke color.
    pub fn border(&self) -> Color32 {
        self.editor.border
    }

    /// Destructive ink.
    pub fn danger(&self) -> Color32 {
        self.editor.destructive
    }

    pub fn bg(&self) -> ThemeVariant {
        match self.current {
            Mode::Light => self.bright,
            Mode::Dark => self.dim,
        }
    }

    pub fn light(&self) -> bool {
        match self.current {
            Mode::Light => true,
            Mode::Dark => false,
        }
    }

    pub fn dark(&self) -> bool {
        !self.light()
    }

    /// Returns the foreground neutral color used for text and icons.
    pub fn neutral_fg(&self) -> Color32 {
        self.editor.foreground
    }

    /// Returns the muted foreground color used for de-emphasized elements
    /// like markdown list markers, comments, and find counts.
    pub fn neutral_fg_secondary(&self) -> Color32 {
        self.editor.muted_foreground
    }

    /// Hairline border / rule stroke color.
    pub fn neutral(&self) -> Color32 {
        self.editor.border
    }

    /// Wash amount: rest → `neutral_fg` on hover.
    pub const HOVER_WASH: f32 = 0.05;
    /// Wash amount: rest → `neutral_fg` while pressed.
    pub const PRESS_WASH: f32 = 0.10;

    /// `rest` blended toward `neutral_fg` by `amount` (clamped 0..=1).
    pub fn wash_toward_neutral_fg(&self, rest: Color32, amount: f32) -> Color32 {
        rest.lerp_to_gamma(self.neutral_fg(), amount.clamp(0.0, 1.0))
    }

    /// Solid subtle neutral tone derived from muted and foreground — used for
    /// blockquote bars and non-hairline dividers.
    pub fn neutral_bg_tertiary(&self) -> Color32 {
        self.editor
            .muted
            .lerp_to_gamma(self.editor.foreground, 0.14)
    }

    /// Secondary background — muted surfaces such as code blocks and headers.
    pub fn neutral_bg_secondary(&self) -> Color32 {
        self.editor.muted
    }

    /// Primary background — editable note surface.
    pub fn neutral_bg(&self) -> Color32 {
        self.editor.background
    }
}

/// Returns the color that, painted at opacity `alpha` over `background`,
/// composites to `target` (`target = alpha·x + (1−alpha)·background`,
/// solved for `x`). Painting the result over a *different* background lets
/// that background show through while keeping the `target` look over
/// `background` — e.g. a code pill that matches its opaque appearance over
/// the page yet lets a selection behind it bleed through. Solved in egui's
/// gamma (sRGB-byte) blend space; channels clamp to `[0, 255]`, so an
/// `alpha` too low to reach `target` degrades gracefully.
pub fn translucent_over(target: Color32, background: Color32, alpha: f32) -> Color32 {
    let a = alpha.clamp(f32::EPSILON, 1.0);
    let solve = |t: u8, b: u8| {
        (((t as f32) - (1.0 - a) * (b as f32)) / a)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(
        solve(target.r(), background.r()),
        solve(target.g(), background.g()),
        solve(target.b(), background.b()),
        (a * 255.0).round() as u8,
    )
}

pub fn ensure_normal_text_contrast(color: Color32, background: Color32) -> Color32 {
    if contrast_ratio(color, background).passes_normal_text() {
        return color;
    }

    let toward_black = contrast_ratio(Color32::BLACK, background);
    let toward_white = contrast_ratio(Color32::WHITE, background);
    let target = if toward_black >= toward_white {
        Color32::BLACK
    } else {
        Color32::WHITE
    };

    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    for _ in 0..12 {
        let mid = (lo + hi) / 2.0;
        if contrast_ratio(color.lerp_to_gamma(target, mid), background).passes_normal_text() {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    color.lerp_to_gamma(target, hi)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContrastRatio {
    /// Below the 3:1 threshold used for large text and non-text UI.
    Low,
    /// Meets 3:1, used for large text and non-text UI.
    LargeText,
    /// Meets 4.5:1, used for normal text.
    NormalText,
    /// Maximum 21:1 contrast, pure black against pure white.
    Maximum,
}

impl ContrastRatio {
    pub fn passes_normal_text(self) -> bool {
        self >= Self::NormalText
    }
}

/// WCAG contrast threshold between two opaque colors.
pub fn contrast_ratio(a: Color32, b: Color32) -> ContrastRatio {
    let a = relative_luminance(a);
    let b = relative_luminance(b);
    let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
    let ratio = (lighter + 0.05) / (darker + 0.05);
    if (ratio - 21.0).abs() < 0.01 {
        ContrastRatio::Maximum
    } else if ratio >= 4.5 {
        ContrastRatio::NormalText
    } else if ratio >= 3.0 {
        ContrastRatio::LargeText
    } else {
        ContrastRatio::Low
    }
}

/// Chooses dark ink (`#16161a`) or white for higher WCAG 2.1 contrast on `bg`.
pub fn contrast_ink(bg: Color32) -> Color32 {
    const DARK_INK: Color32 = Color32::from_rgb(0x16, 0x16, 0x1a);
    let bg_l = relative_luminance(bg);
    let dark_l = relative_luminance(DARK_INK);
    let dark_ratio = (bg_l.max(dark_l) + 0.05) / (bg_l.min(dark_l) + 0.05);
    let white_ratio = 1.05 / (bg_l + 0.05);
    if dark_ratio >= white_ratio {
        DARK_INK
    } else {
        Color32::WHITE
    }
}

fn relative_luminance(color: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Palette {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
}

impl ThemeVariant {
    pub fn get_color(&self, p: Palette) -> Color32 {
        match p {
            Palette::Black => self.black,
            Palette::Red => self.red,
            Palette::Green => self.green,
            Palette::Yellow => self.yellow,
            Palette::Blue => self.blue,
            Palette::Magenta => self.magenta,
            Palette::Cyan => self.cyan,
            Palette::White => self.white,
        }
    }
}

impl Theme {
    pub fn default(current: Mode) -> Self {
        Self::default_theme(current)
    }

    pub fn default_theme(current: Mode) -> Self {
        let light = EditorTheme::light();
        let dark = EditorTheme::dark();
        let editor = match current {
            Mode::Light => light,
            Mode::Dark => dark,
        };
        Self {
            current,
            dim: ThemeVariant {
                black: dark.background,
                red: light.destructive,
                green: Color32::from_rgb(0x00, 0xB3, 0x71),
                yellow: Color32::from_rgb(0xE6, 0xAC, 0x00),
                blue: Color32::from_rgb(0x20, 0x7F, 0xDF),
                magenta: Color32::from_rgb(0x78, 0x55, 0xAA),
                cyan: Color32::from_rgb(0x00, 0xBB, 0xCC),
                white: dark.foreground,
                grey: dark.muted,
            },
            light_prefs: Preferences {
                primary: Palette::Blue,
                secondary: Palette::Green,
                tertiary: Palette::Magenta,
                quaternary: Palette::Cyan,
            },
            bright: ThemeVariant {
                black: light.foreground,
                grey: light.muted,
                red: dark.destructive,
                green: Color32::from_rgb(0x67, 0xE4, 0xB6),
                yellow: Color32::from_rgb(0xFF, 0xDB, 0x70),
                blue: Color32::from_rgb(0x66, 0xB2, 0xFF),
                magenta: Color32::from_rgb(0xAC, 0x8C, 0xD9),
                cyan: Color32::from_rgb(0x6E, 0xEC, 0xF7),
                white: light.background,
            },
            dark_prefs: Preferences {
                primary: Palette::Blue,
                secondary: Palette::Green,
                tertiary: Palette::Magenta,
                quaternary: Palette::Cyan,
            },
            editor,
        }
    }

    /// Builds a [`Theme`] carrying the given [`EditorTheme`] surface tokens
    /// while preserving readable syntax and callout hues for that appearance.
    pub fn from_editor_theme(editor: EditorTheme) -> Self {
        let mode = if editor.dark_mode {
            Mode::Dark
        } else {
            Mode::Light
        };
        let mut theme = Self::default_theme(mode);
        if editor.dark_mode {
            theme.dim.black = editor.background;
            theme.dim.grey = editor.muted;
            theme.dim.white = editor.foreground;
            theme.bright.red = editor.destructive;
        } else {
            theme.bright.white = editor.background;
            theme.bright.grey = editor.muted;
            theme.bright.black = editor.foreground;
            theme.dim.red = editor.destructive;
        }
        theme.editor = editor;
        theme
    }
}

pub trait ThemeExt {
    fn set_lb_theme(&self, t: Theme);
    fn get_lb_theme(&self) -> Theme;
}

impl ThemeExt for egui::Context {
    fn set_lb_theme(&self, t: Theme) {
        self.memory_mut(|m| m.data.insert_temp(Id::unique("theme"), t));
        self.set_visuals(t.base_visuals());
    }

    /// The theme an app set with [`set_theme`] (for the current light or dark
    /// appearance), then [`ThemeExt::set_lb_theme`], or the default theme for
    /// egui's light or dark mode.
    fn get_lb_theme(&self) -> Theme {
        let dark_mode = self.global_style().visuals.dark_mode;
        if let Some(editor) = self.data(|d| d.get_temp::<EditorTheme>(editor_theme_id(dark_mode))) {
            return Theme::from_editor_theme(editor);
        }
        self.memory_mut(|m| m.data.get_temp(Id::unique("theme")))
            .unwrap_or_else(|| {
                let mode = if dark_mode { Mode::Dark } else { Mode::Light };
                Theme::default(mode)
            })
    }
}

impl Theme {
    fn base_visuals(&self) -> egui::Visuals {
        let mut base = egui::Visuals {
            dark_mode: self.current == Mode::Dark,
            override_text_color: None,
            window_fill: self.neutral_bg_secondary(),
            extreme_bg_color: self.neutral_bg(),
            selection: style::Selection {
                bg_fill: self.selection_bg(),
                stroke: Stroke::new(1.0_f32, self.neutral_fg()),
            },
            hyperlink_color: self.accent(),
            faint_bg_color: self.neutral_bg_secondary(),
            code_bg_color: self.neutral_bg_secondary(),
            warn_fg_color: self.fg().yellow,
            error_fg_color: self.fg().red,
            panel_fill: self.neutral_bg_secondary(),
            ..if self.current == Mode::Light {
                Visuals::light()
            } else {
                Visuals::dark()
            }
        };

        base.widgets.noninteractive.bg_fill = self.neutral_bg_tertiary();
        base.widgets.noninteractive.weak_bg_fill = self.neutral_bg_tertiary();
        base.widgets.noninteractive.fg_stroke.color = self.neutral_fg();
        base.widgets.noninteractive.bg_stroke.color = self.neutral();

        base.widgets.inactive.bg_fill = self.neutral_bg_tertiary();
        base.widgets.inactive.weak_bg_fill = self.neutral_bg_tertiary();
        base.widgets.inactive.fg_stroke.color = self.neutral_fg();
        base.widgets.inactive.bg_stroke.color = self.neutral();

        // Hover/press are programmatic ink washes on the resting control plate
        // (tertiary), not a jump to `neutral()` hairline grey.
        let control_rest = self.neutral_bg_tertiary();
        base.widgets.hovered.bg_fill = self.wash_toward_neutral_fg(control_rest, Self::HOVER_WASH);
        base.widgets.hovered.weak_bg_fill =
            self.wash_toward_neutral_fg(control_rest, Self::HOVER_WASH);
        base.widgets.hovered.fg_stroke.color = self.neutral_fg();
        base.widgets.hovered.bg_stroke.color = self.neutral();

        base.widgets.active.bg_fill = self.wash_toward_neutral_fg(control_rest, Self::PRESS_WASH);
        base.widgets.active.weak_bg_fill =
            self.wash_toward_neutral_fg(control_rest, Self::PRESS_WASH);
        base.widgets.active.fg_stroke.color = self.neutral_fg();
        base.widgets.active.bg_stroke.color = self.neutral();

        base.widgets.open.bg_fill = self.neutral_bg_tertiary();
        base.widgets.open.weak_bg_fill = self.neutral_bg_tertiary();
        base.widgets.open.fg_stroke.color = self.neutral_fg();
        base.widgets.open.bg_stroke.color = self.neutral();

        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Composite `src` over `dst` the way egui blends premultiplied colors
    /// in gamma space: `out = src_premul + (1 − src_a)·dst`.
    fn over(src: Color32, dst: Color32) -> [u8; 3] {
        let sa = src.a() as f32 / 255.0;
        let f = |s: u8, d: u8| (s as f32 + (1.0 - sa) * d as f32).round() as u8;
        [
            f(src.r(), dst.r()),
            f(src.g(), dst.g()),
            f(src.b(), dst.b()),
        ]
    }

    /// `translucent_over` must reproduce `target` when composited back over
    /// `background` — verified for the actual code-pill colors in both
    /// themes so clamping never silently shifts the unselected look.
    #[test]
    fn translucent_over_round_trips_code_pill() {
        for (label, mode) in [("light", Mode::Light), ("dark", Mode::Dark)] {
            let theme = Theme::default(mode);
            let target = theme.neutral_bg_secondary();
            let bg = theme.neutral_bg();
            let x = translucent_over(target, bg, 0.5);
            let got = over(x, bg);
            for (g, t) in got.iter().zip([target.r(), target.g(), target.b()]) {
                assert!(
                    (*g as i32 - t as i32).abs() <= 2,
                    "{label}: composite {got:?} != target {:?}",
                    [target.r(), target.g(), target.b()]
                );
            }
        }
    }

    #[test]
    fn selection_bg_is_distinct_from_brand_soft_and_preserves_text_contrast() {
        for (label, mode) in [("light", Mode::Light), ("dark", Mode::Dark)] {
            let theme = Theme::default(mode);
            let sel = theme.selection_bg();
            let soft = theme.accent_soft();
            assert!(
                sel.a() > soft.a(),
                "{label}: selection_bg alpha {} should exceed brand_soft alpha {}",
                sel.a(),
                soft.a()
            );
            assert_eq!(theme.base_visuals().selection.bg_fill, sel);
            for (surface_name, surface) in [
                ("background", theme.neutral_bg()),
                ("code_block", theme.muted()),
            ] {
                let blended = over(sel, surface);
                let blended_color = Color32::from_rgb(blended[0], blended[1], blended[2]);
                assert!(
                    contrast_ratio(theme.neutral_fg(), blended_color).passes_normal_text(),
                    "{label}/{surface_name}: foreground text contrast dropped below 4.5:1 over {blended_color:?}"
                );
            }
        }
    }

    #[test]
    fn contrast_ratio_classifies_wcag_thresholds() {
        assert_eq!(
            contrast_ratio(Color32::BLACK, Color32::WHITE),
            ContrastRatio::Maximum
        );
        assert_eq!(
            contrast_ratio(Color32::WHITE, Color32::WHITE),
            ContrastRatio::Low
        );
    }

    #[test]
    fn system_accents_adjust_to_pass_normal_text() {
        let light_accents = [
            Color32::from_rgb(0xFF, 0x38, 0x3C),
            Color32::from_rgb(0xFF, 0x8D, 0x28),
            Color32::from_rgb(0xFF, 0xCC, 0x00),
            Color32::from_rgb(0x34, 0xC7, 0x59),
            Color32::from_rgb(0x00, 0x88, 0xFF),
            Color32::from_rgb(0xCB, 0x30, 0xE0),
            Color32::from_rgb(0xFF, 0x2D, 0x55),
            Color32::from_rgb(0x8E, 0x8E, 0x93),
        ];
        let dark_accents = [
            Color32::from_rgb(0xFF, 0x42, 0x45),
            Color32::from_rgb(0xFF, 0x92, 0x30),
            Color32::from_rgb(0xFF, 0xD6, 0x00),
            Color32::from_rgb(0x30, 0xD1, 0x58),
            Color32::from_rgb(0x00, 0x91, 0xFF),
            Color32::from_rgb(0xDB, 0x34, 0xF2),
            Color32::from_rgb(0xFF, 0x37, 0x5F),
            Color32::from_rgb(0x8E, 0x8E, 0x93),
        ];

        let theme = Theme::default(Mode::Light);
        for accent in light_accents {
            let adjusted = ensure_normal_text_contrast(accent, theme.bright.grey);
            assert!(contrast_ratio(adjusted, theme.bright.grey).passes_normal_text());
        }
        for accent in dark_accents {
            let adjusted = ensure_normal_text_contrast(accent, theme.dim.grey);
            assert!(contrast_ratio(adjusted, theme.dim.grey).passes_normal_text());
        }

        // Colors that already pass stay as they are.
        let (dark_blue, light_blue) = (
            Color32::from_rgb(0x00, 0x6B, 0xC9),
            Color32::from_rgb(0x00, 0x91, 0xFF),
        );
        assert_eq!(
            ensure_normal_text_contrast(dark_blue, theme.bright.grey),
            dark_blue
        );
        assert_eq!(
            ensure_normal_text_contrast(light_blue, theme.dim.grey),
            light_blue
        );
    }
}
