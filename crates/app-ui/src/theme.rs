//! The egui theme: the light and dark colors, built from the legacy app's
//! CSS design tokens, which are OKLCH colors this module converts to sRGB;
//! the corner radii and type scale; the spacing scale and its roles; and
//! the sizes of the interface's parts. `docs/design/spacing.md` explains
//! the spacing scale.

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Margin, Rgba, Shadow, Stroke, Style, TextStyle,
    Theme, ThemePreference, Visuals,
    theme::{DefaultStyle, StyleProvider},
    vec2,
    widget_style::{StyleArgs, TextEditStyle, WidgetState},
};

/// The design tokens of one appearance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color32,
    pub foreground: Color32,
    pub popover: Color32,
    pub primary: Color32,
    pub primary_foreground: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub muted_foreground: Color32,
    pub accent: Color32,
    pub destructive: Color32,
    pub border: Color32,
    pub input: Color32,
    pub ring: Color32,
    pub sidebar: Color32,
    pub sidebar_accent: Color32,
    pub sidebar_border: Color32,
    /// The marks over a PDF page's search matches, and over the current
    /// match. They lie over the page's own pixels, so they let the text
    /// show through.
    pub search_match: Color32,
    pub current_search_match: Color32,
}

/// The marks over a PDF's matches in either appearance: the note
/// editor's light find colors, a neutral grey and its yellow at half
/// strength, which come out the same over a white page as the editor's
/// over a white note. A page stays white in the dark appearance, so its
/// marks keep the light colors.
const SEARCH_MATCH: Color32 = Color32::from_rgba_unmultiplied_const(0x10, 0x10, 0x10, 46);
const CURRENT_SEARCH_MATCH: Color32 = Color32::from_rgba_unmultiplied_const(0xE6, 0xAC, 0x00, 128);

impl Palette {
    pub fn light() -> Self {
        Self {
            background: oklch(1.0, 0.0, 0.0),
            foreground: oklch(0.145, 0.0, 0.0),
            popover: oklch(1.0, 0.0, 0.0),
            primary: oklch(0.205, 0.0, 0.0),
            primary_foreground: oklch(0.985, 0.0, 0.0),
            secondary: oklch(0.97, 0.0, 0.0),
            muted: oklch(0.97, 0.0, 0.0),
            muted_foreground: oklch(0.556, 0.0, 0.0),
            accent: oklch(0.97, 0.0, 0.0),
            destructive: oklch(0.577, 0.245, 27.325),
            border: oklch(0.922, 0.0, 0.0),
            input: oklch(0.922, 0.0, 0.0),
            ring: oklch(0.708, 0.0, 0.0),
            sidebar: oklch(0.985, 0.0, 0.0),
            sidebar_accent: oklch(0.97, 0.0, 0.0),
            sidebar_border: oklch(0.922, 0.0, 0.0),
            search_match: SEARCH_MATCH,
            current_search_match: CURRENT_SEARCH_MATCH,
        }
    }

    pub fn dark() -> Self {
        Self {
            background: oklch(0.145, 0.0, 0.0),
            foreground: oklch(0.985, 0.0, 0.0),
            popover: oklch(0.205, 0.0, 0.0),
            primary: oklch(0.922, 0.0, 0.0),
            primary_foreground: oklch(0.205, 0.0, 0.0),
            secondary: oklch(0.269, 0.0, 0.0),
            muted: oklch(0.269, 0.0, 0.0),
            muted_foreground: oklch(0.708, 0.0, 0.0),
            accent: oklch(0.269, 0.0, 0.0),
            destructive: oklch(0.704, 0.191, 22.216),
            border: oklch_alpha(1.0, 0.0, 0.0, 0.10),
            input: oklch_alpha(1.0, 0.0, 0.0, 0.15),
            ring: oklch(0.556, 0.0, 0.0),
            sidebar: oklch(0.205, 0.0, 0.0),
            sidebar_accent: oklch(0.269, 0.0, 0.0),
            sidebar_border: oklch_alpha(1.0, 0.0, 0.0, 0.10),
            search_match: SEARCH_MATCH,
            current_search_match: CURRENT_SEARCH_MATCH,
        }
    }

    /// The palette of the appearance `ui` draws with.
    pub fn of(ctx: &egui::Context) -> Self {
        match ctx.theme() {
            Theme::Light => Self::light(),
            Theme::Dark => Self::dark(),
        }
    }
}

/// A plugin's palette color in the appearance `ctx` draws with: the
/// system colors of Apple's platforms, a shade lighter in the dark.
pub fn plugin_color(ctx: &egui::Context, color: app_core::PluginColor) -> Color32 {
    use app_core::PluginColor as C;
    let dark = ctx.theme() == Theme::Dark;
    let [light, night] = match color {
        C::Red => [0xFF3B30, 0xFF453A],
        C::Orange => [0xFF9500, 0xFF9F0A],
        C::Yellow => [0xFFCC00, 0xFFD60A],
        C::Green => [0x34C759, 0x30D158],
        C::Blue => [0x007AFF, 0x0A84FF],
        C::Purple => [0xAF52DE, 0xBF5AF2],
        C::Brown => [0xA2845E, 0xAC8E68],
        C::Gray => [0x8E8E93, 0x98989D],
    };
    let hex: u32 = if dark { night } else { light };
    let [_, red, green, blue] = hex.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

/// `--radius` is 0.625rem: 10 px.
const RADIUS: f32 = 10.0;

/// The legacy app's radius scale, `calc(var(--radius) * n)`.
pub fn radius(scale: f32) -> CornerRadius {
    CornerRadius::same((RADIUS * scale).round() as u8)
}

/// The radius of the legacy app's buttons and fields, `rounded-2xl`: a
/// pill at every height they come in.
pub fn pill() -> CornerRadius {
    radius(1.8)
}

/// The UI type scale: supporting (12 px), body (14 px) and title (16 px).
pub const SUPPORTING_SIZE: f32 = 12.0;
pub const BODY_SIZE: f32 = 14.0;
pub const TITLE_SIZE: f32 = 16.0;

/// The rows of the sidebar's lists, the file tree's included: a step
/// under body text, as the system's own sidebars set theirs, so the
/// sidebar reads as navigation beside the content rather than competing
/// with it, while staying larger than its 12 px section labels.
pub const SIDEBAR_SIZE: f32 = 13.0;

/// The title a screen opens with — page headers (Tasks, Calendar, Projects,
/// Files, Inbox), Settings sections, and the folder chooser — so every screen
/// shares one consistent title scale.
pub const LARGE_TITLE_SIZE: f32 = 22.0;

/// Period page headings (such as Calendar's month) share [`LARGE_TITLE_SIZE`]
/// so every page header matches.
pub const PERIOD_TITLE_SIZE: f32 = LARGE_TITLE_SIZE;

/// The spacing scale, in points: egui's logical points. Every gap,
/// padding and margin in the interface is one of these ten values, a role
/// that names one (see [`Spacing`]), a sum of them, or a position derived
/// from the sizes below. Each is named by its value, so adding a step
/// renames nothing.
pub const SPACE_0: f32 = 0.0;
pub const SPACE_2: f32 = 2.0;
pub const SPACE_4: f32 = 4.0;
pub const SPACE_6: f32 = 6.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;
pub const SPACE_48: f32 = 48.0;

/// A hairline stroke's width. A negative one overlaps two borders.
pub const HAIRLINE: f32 = 1.0;

/// What each kind of gap in the interface is, at one density. Screens and
/// the plugin view's widget kit space their parts with these roles rather
/// than with the scale's values, so a density changes in one place.
/// Plugins never choose spacing: the kit maps each layout a plugin asks
/// for to a role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// Between items that read as one group, such as Back and Forward.
    pub gap_tight: f32,
    /// Between an icon and its label.
    pub gap_icon: f32,
    /// Between sibling controls in a row.
    pub gap_inline: f32,
    /// Between a header and its control, and between items in a form.
    pub gap_stack: f32,
    /// Between the sections of a page or a Settings screen.
    pub gap_section: f32,
    /// From a menu's or a popover's edge to its rows.
    pub inset_popover: f32,
    /// The padding at each end of a list's, a tree's or a menu's row.
    pub inset_row: f32,
    /// From the sidebar's and the side panel's edges to their content.
    pub inset_panel: f32,
    /// From a page's, a dialog's or Settings' edges to their content.
    pub inset_page: f32,
}

impl Spacing {
    /// The desktop's density.
    pub const DESKTOP: Self = Self {
        gap_tight: SPACE_2,
        gap_icon: SPACE_6,
        gap_inline: SPACE_8,
        gap_stack: SPACE_8,
        gap_section: SPACE_24,
        inset_popover: SPACE_4,
        inset_row: SPACE_8,
        inset_panel: SPACE_16,
        inset_page: SPACE_24,
    };
}

fn spacing_key() -> egui::Id {
    egui::Id::unique("noura-spacing")
}

/// The spacing roles `ctx` draws with: the ones [`set_spacing`] gave it,
/// or [`Spacing::DESKTOP`].
pub fn spacing(ctx: &egui::Context) -> Spacing {
    ctx.data(|data| data.get_temp::<Spacing>(spacing_key()))
        .unwrap_or(Spacing::DESKTOP)
}

/// Draw `ctx` with the spacing roles `roles`, egui's own widgets
/// included.
pub fn set_spacing(ctx: &egui::Context, roles: Spacing) {
    ctx.data_mut(|data| data.insert_temp(spacing_key(), roles));
    ctx.all_styles_mut(|style| apply_spacing(style, &roles));
}

/// Set egui's spacing from `roles`, so its own widgets space themselves
/// as Noura's do.
fn apply_spacing(style: &mut Style, roles: &Spacing) {
    let spacing = &mut style.spacing;
    spacing.item_spacing = vec2(roles.gap_inline, roles.gap_stack);
    spacing.menu_margin = margin(roles.inset_popover);
    spacing.window_margin = margin(roles.inset_panel);
    spacing.menu_spacing = roles.gap_tight;
    spacing.icon_spacing = roles.gap_icon;
    // Text sits centered in a control's height, as an icon does.
    spacing.button_padding = vec2(SPACE_12, centered(CONTROL_HEIGHT, ICON));
    spacing.interact_size = vec2(CONTROL_HEIGHT, CONTROL_HEIGHT);
    // egui indents by an icon and the space after it.
    spacing.indent = ICON_SMALL + roles.gap_icon;
}

/// A margin of `points` on every side.
pub fn margin(points: f32) -> Margin {
    Margin::same(points as i8)
}

/// A margin of `x` at each side and `y` at the top and bottom.
pub fn margin_xy(x: f32, y: f32) -> Margin {
    Margin::symmetric(x as i8, y as i8)
}

/// The space on each side of `content` centered in `outer`.
pub fn centered(outer: f32, content: f32) -> f32 {
    (outer - content) / 2.0
}

/// The sizes of the interface's parts. They aren't spacing, and a touch
/// client changes them without touching the spacing scale.
///
/// A row in a list, a tree or a small control.
pub const ROW_HEIGHT: f32 = 28.0;
/// A field's and a button's height.
pub const CONTROL_HEIGHT: f32 = 32.0;
/// The title bar row across the window's top.
pub const TITLE_BAR_HEIGHT: f32 = 36.0;
/// The rail's width, and the side of each of its items.
pub const RAIL_WIDTH: f32 = 48.0;
pub const RAIL_ITEM: f32 = 32.0;
/// The side of an icon button in the title bar row.
pub const TITLE_BUTTON: f32 = 32.0;
/// The two icon sizes.
pub const ICON_SMALL: f32 = 16.0;
pub const ICON: f32 = 20.0;

/// The height of a menu's row. Rows sit edge to edge, so the menu's
/// rhythm is its rows' and nothing between them.
pub const MENU_ROW: f32 = 28.0;

/// Tracking for interface text `size` points high, in points. Body sizes
/// keep the font's own spacing; titles from 18 points tighten as they
/// grow, since letters drawn large read too far apart. The curve is
/// Inter's dynamic metrics (<https://rsms.me/inter/dynmetrics/>), which
/// suits a grotesk like Public Sans.
pub fn tracking(size: f32) -> f32 {
    if size < 18.0 {
        0.0
    } else {
        (-0.0223 + 0.185 * (-0.1745 * size).exp()) * size
    }
}

/// Text in the interface font at `size` and `weight`, tracked for its
/// size.
pub fn text(
    ctx: &egui::Context,
    text: impl Into<String>,
    size: f32,
    weight: Weight,
) -> egui::RichText {
    egui::RichText::new(text)
        .font(font(ctx, size, weight))
        .extra_letter_spacing(tracking(size))
}

/// The style of every menu: egui's, with rows [`MENU_ROW`] tall and edge
/// to edge, labels `inset_popover` and `inset_row` in from the menu's
/// edge, and a hover fill whose corners sit concentric with the menu's,
/// `inset_popover` inside them.
pub fn menu_style(style: &mut Style) {
    egui::containers::menu::menu_style(style);
    let roles = Spacing::DESKTOP;
    style.spacing.button_padding = vec2(roles.inset_row, SPACE_0);
    style.spacing.interact_size.y = MENU_ROW;
    style.spacing.item_spacing.y = SPACE_0;
    let corner =
        CornerRadius::same((pill().nw - roles.inset_popover as u8).min((MENU_ROW / 2.0) as u8));
    let widgets = &mut style.visuals.widgets;
    for state in [
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = corner;
    }
}

/// The weights the legacy app sets its labels and titles in, besides
/// regular: `font-medium` and `font-semibold`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
}

impl Weight {
    fn family_name(self) -> Option<&'static str> {
        match self {
            Self::Regular => None,
            Self::Medium => Some("medium"),
            Self::Semibold => Some("semibold"),
        }
    }

    fn value(self) -> f32 {
        match self {
            Self::Regular => 400.0,
            Self::Medium => 500.0,
            Self::Semibold => 600.0,
        }
    }
}

/// Give `fonts` the medium and semibold weights of the variable interface
/// fonts `keys`: each weight is a font family of its own, the fonts at that
/// weight first and the proportional fonts behind them for missing glyphs.
pub fn add_weights(fonts: &mut egui::FontDefinitions, keys: &[&str]) {
    let fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for weight in [Weight::Medium, Weight::Semibold] {
        let Some(name) = weight.family_name() else {
            continue;
        };
        let mut family = Vec::new();
        for key in keys {
            let Some(data) = fonts.font_data.get(*key).cloned() else {
                continue;
            };
            // A later coordinate for an axis replaces an earlier one.
            let mut tweak = data.tweak.clone();
            tweak.coords.push("wght", weight.value());
            let weighted = format!("{key}-{name}");
            fonts.font_data.insert(
                weighted.clone(),
                std::sync::Arc::new(egui::FontData {
                    tweak,
                    ..(*data).clone()
                }),
            );
            family.push(weighted);
        }
        family.extend(fallbacks.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
}

/// The interface font at `size` in `weight`, or in the regular weight
/// when the interface font has no weights.
pub fn font(ctx: &egui::Context, size: f32, weight: Weight) -> FontId {
    let family = weight
        .family_name()
        .map(|name| FontFamily::Name(name.into()))
        .filter(|family| ctx.fonts(|fonts| fonts.definitions().families.contains_key(family)))
        .unwrap_or(FontFamily::Proportional);
    FontId::new(size, family)
}

/// The interface font's drawn italic at `size`, or the upright font when
/// the interface font has no italic, for text to slant with
/// [`egui::RichText::italics`].
pub fn italic_font(ctx: &egui::Context, size: f32) -> (FontId, bool) {
    let family = FontFamily::Name(crate::fonts::ITALIC_FAMILY.into());
    if ctx.fonts(|fonts| fonts.definitions().families.contains_key(&family)) {
        (FontId::new(size, family), true)
    } else {
        (FontId::proportional(size), false)
    }
}

/// Install the interface font, the light and dark styles, and follow the
/// system appearance
/// until the app applies this device's choice. egui's own zoom keys stay
/// off: zoom steps through `app-core`'s levels instead.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(crate::fonts::definitions());
    ctx.set_style_of(Theme::Light, style(Palette::light(), Visuals::light()));
    ctx.set_style_of(Theme::Dark, style(Palette::dark(), Visuals::dark()));
    ctx.replace_widget_theme::<TextEditStyle>(Fields);
    ctx.options_mut(|options| {
        options.theme_preference = ThemePreference::System;
        options.zoom_with_keyboard = false;
    });
}

fn style(palette: Palette, mut visuals: Visuals) -> Style {
    let proportional = |size| FontId::new(size, FontFamily::Proportional);
    let mut style = Style {
        text_styles: [
            (TextStyle::Small, proportional(SUPPORTING_SIZE)),
            (TextStyle::Body, proportional(BODY_SIZE)),
            (TextStyle::Button, proportional(BODY_SIZE)),
            (TextStyle::Heading, proportional(TITLE_SIZE)),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
        ]
        .into(),
        ..Style::default()
    };

    apply_spacing(&mut style, &Spacing::DESKTOP);
    // Every scroll bar keeps out of the way, as the system's do: a thin
    // handle and no track, shown only while you point at the area or
    // scroll it.
    let scroll = &mut style.spacing.scroll;
    scroll.floating = true;
    scroll.bar_width = 6.0;
    scroll.floating_width = 4.0;
    scroll.bar_outer_margin = SPACE_4;
    scroll.dormant_background_opacity = 0.0;
    scroll.active_background_opacity = 0.0;
    scroll.interact_background_opacity = 0.0;
    scroll.dormant_handle_opacity = 0.0;
    scroll.active_handle_opacity = 0.35;
    scroll.interact_handle_opacity = 0.6;

    visuals.override_text_color = None;
    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.popover;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    // Dialogs and menus take the legacy popover shapes: 24 px dialogs,
    // 18 px menus, a hairline ring and a soft shadow.
    visuals.window_corner_radius = CornerRadius::same(24);
    visuals.menu_corner_radius = pill();
    visuals.window_shadow = Shadow {
        offset: [0, 20],
        blur: 25,
        spread: 0,
        color: Color32::from_black_alpha(26),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 10],
        blur: 15,
        spread: 0,
        color: Color32::from_black_alpha(26),
    };
    visuals.extreme_bg_color = palette.background;
    visuals.faint_bg_color = palette.muted;
    visuals.code_bg_color = palette.muted;
    visuals.error_fg_color = palette.destructive;
    visuals.hyperlink_color = palette.foreground;
    visuals.selection.bg_fill = palette.ring.gamma_multiply(0.5);
    visuals.selection.stroke = Stroke::new(1.0, palette.foreground);

    // Buttons are the legacy outline buttons: a pill with a hairline
    // border, filled on hover.
    let (fill, hover) = if palette == Palette::dark() {
        (Color32::TRANSPARENT, palette.input.gamma_multiply(0.3))
    } else {
        (palette.background, palette.muted)
    };
    visuals.text_edit_bg_color = Some(palette.input.gamma_multiply(0.5));
    let widgets = &mut visuals.widgets;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = pill();
        state.fg_stroke = Stroke::new(1.0, palette.foreground);
        state.bg_stroke = Stroke::new(1.0, palette.border);
        state.expansion = 0.0;
    }
    widgets.noninteractive.bg_fill = palette.background;
    widgets.noninteractive.weak_bg_fill = palette.background;
    widgets.inactive.bg_fill = palette.input.gamma_multiply(0.9);
    widgets.inactive.weak_bg_fill = fill;
    widgets.hovered.bg_fill = palette.input;
    widgets.hovered.weak_bg_fill = hover;
    widgets.active.bg_fill = palette.input;
    widgets.active.weak_bg_fill = hover;
    widgets.active.bg_stroke = Stroke::new(1.0, palette.ring);
    widgets.open.bg_fill = palette.muted;
    widgets.open.weak_bg_fill = palette.muted;

    style.visuals = visuals;
    style
}

/// The legacy app's fields: a pill filled with `--input` at half
/// strength and no border, ringed in `--ring` while it has the keyboard.
struct Fields;

impl StyleProvider<TextEditStyle> for Fields {
    fn style(&mut self, args: &StyleArgs<'_>) -> TextEditStyle {
        let mut style: TextEditStyle = DefaultStyle.style(args);
        let palette = if args.style.visuals.dark_mode {
            Palette::dark()
        } else {
            Palette::light()
        };
        let frame = &mut style.atom_layout.frame;
        frame.corner_radius = pill();
        // Text sits centered in the field's height.
        frame.inner_margin = margin_xy(SPACE_12, centered(CONTROL_HEIGHT, ICON));
        if frame.fill != Color32::TRANSPARENT {
            frame.fill = palette.input.gamma_multiply(0.5);
        }
        if args.state == WidgetState::Active {
            frame.stroke = Stroke::new(1.0, palette.ring);
            frame.shadow = Shadow {
                offset: [0, 0],
                blur: 0,
                spread: 3,
                color: palette.ring.gamma_multiply(0.3),
            };
        } else {
            frame.stroke = Stroke::NONE;
        }
        style.hint_text_color = palette.muted_foreground;
        style
    }
}

/// Convert an OKLCH color (lightness 0 to 1, chroma, hue in degrees) to
/// sRGB, clamping colors outside the sRGB gamut.
pub fn oklch(lightness: f32, chroma: f32, hue: f32) -> Color32 {
    oklch_alpha(lightness, chroma, hue, 1.0)
}

/// [`oklch`] with an alpha, as in `oklch(1 0 0 / 10%)`.
pub fn oklch_alpha(lightness: f32, chroma: f32, hue: f32, alpha: f32) -> Color32 {
    let (sin, cos) = hue.to_radians().sin_cos();
    let (a, b) = (chroma * cos, chroma * sin);
    // OKLab to linear sRGB, by the matrices that define OKLab.
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let red = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let green = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let blue = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    let linear = Rgba::from_rgb(
        red.clamp(0.0, 1.0),
        green.clamp(0.0, 1.0),
        blue.clamp(0.0, 1.0),
    );
    let [red, green, blue, _] = Color32::from(linear).to_array();
    Color32::from_rgba_unmultiplied(red, green, blue, (alpha * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(color: Color32, hex: u32) -> bool {
        let expected = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
        color.to_array()[..3]
            .iter()
            .zip(expected)
            .all(|(actual, expected)| actual.abs_diff(expected) <= 2)
    }

    /// The tokens are Tailwind's neutral and red palette; these are its
    /// published sRGB values.
    #[test]
    fn tokens_convert_to_the_palette_s_srgb_values() {
        for (color, hex) in [
            (oklch(1.0, 0.0, 0.0), 0xffffff),
            (oklch(0.985, 0.0, 0.0), 0xfafafa),
            (oklch(0.97, 0.0, 0.0), 0xf5f5f5),
            (oklch(0.922, 0.0, 0.0), 0xe5e5e5),
            (oklch(0.708, 0.0, 0.0), 0xa1a1a1),
            (oklch(0.556, 0.0, 0.0), 0x737373),
            (oklch(0.269, 0.0, 0.0), 0x262626),
            (oklch(0.205, 0.0, 0.0), 0x171717),
            (oklch(0.145, 0.0, 0.0), 0x0a0a0a),
            (oklch(0.577, 0.245, 27.325), 0xe7000b),
            (oklch(0.704, 0.191, 22.216), 0xff6467),
        ] {
            assert!(close(color, hex), "{color:?} is not #{hex:06x}");
        }
    }

    #[test]
    fn translucent_tokens_keep_their_alpha() {
        assert_eq!(
            oklch_alpha(1.0, 0.0, 0.0, 0.10),
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        );
    }

    #[test]
    fn the_radius_scale_follows_the_legacy_tokens() {
        assert_eq!(
            [radius(0.6), radius(0.8), radius(1.0), radius(1.4), pill()],
            [6, 8, 10, 14, 18].map(CornerRadius::same)
        );
    }
}
