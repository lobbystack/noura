//! The egui theme for Noura's design system: light and dark color tokens,
//! corner radii, surface shadows and frames, the type scale, the spacing
//! scale and its roles, and the sizes of the interface's parts.
//! `docs/design/spacing.md` explains the spacing scale.

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Rgba, Shadow, Stroke, Style,
    TextStyle, Theme, ThemePreference, Visuals,
    theme::{DefaultStyle, StyleProvider},
    vec2,
    widget_style::{StyleArgs, TextEditStyle, WidgetState},
};

/// The design tokens of one appearance in Noura's design system.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color32,
    pub surface: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub foreground: Color32,
    pub popover: Color32,
    pub primary: Color32,
    pub primary_foreground: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub muted_foreground: Color32,
    pub accent: Color32,
    pub brand: Color32,
    pub brand_soft: Color32,
    /// Dedicated fill behind selected text (stronger than `brand_soft` so
    /// selections read clearly on both page and code block surfaces).
    pub selection_fill: Color32,
    pub destructive: Color32,
    pub border: Color32,
    pub input: Color32,
    /// The edge of an unchecked checkbox or radio button, which nothing
    /// else shows: at least 3:1 against every surface one sits on.
    pub box_edge: Color32,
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

const fn hex_rgb(hex: u32) -> Color32 {
    let [_, red, green, blue] = hex.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

fn hex_rgba(hex: u32, alpha: f32) -> Color32 {
    let [_, red, green, blue] = hex.to_be_bytes();
    Color32::from_rgba_unmultiplied(red, green, blue, (alpha * 255.0).round() as u8)
}

impl Palette {
    pub fn light() -> Self {
        Self {
            background: hex_rgb(0xfafafa),
            surface: hex_rgb(0xffffff),
            control: hex_rgb(0xffffff),
            control_hover: hex_rgb(0xf4f4f8),
            foreground: hex_rgb(0x211d1d),
            popover: hex_rgb(0xf7f7fa),
            primary: hex_rgb(0x16161a),
            primary_foreground: hex_rgb(0xffffff),
            secondary: hex_rgb(0xffffff),
            muted: hex_rgb(0xf4f4f7),
            muted_foreground: hex_rgb(0x636161),
            accent: hex_rgb(0xf0f0f5),
            brand: hex_rgb(0x6663d8),
            brand_soft: hex_rgba(0x6663d8, 0.10),
            selection_fill: hex_rgba(0x6663d8, 0.24),
            destructive: hex_rgb(0xd92d20),
            border: hex_rgba(0x211d1d, 0.08),
            input: hex_rgba(0x211d1d, 0.10),
            box_edge: hex_rgb(0x7d7b84),
            ring: hex_rgb(0x6663d8),
            sidebar: hex_rgb(0xf8f8fa),
            sidebar_accent: hex_rgb(0xececf2),
            sidebar_border: hex_rgba(0x211d1d, 0.07),
            search_match: SEARCH_MATCH,
            current_search_match: CURRENT_SEARCH_MATCH,
        }
    }

    pub fn dark() -> Self {
        Self {
            background: hex_rgb(0x0b0b0d),
            surface: hex_rgb(0x16161b),
            control: hex_rgb(0x1c1c21),
            control_hover: hex_rgb(0x24242b),
            foreground: hex_rgb(0xf6f7f4),
            popover: hex_rgb(0x0f0f13),
            primary: hex_rgb(0xf6f7f4),
            primary_foreground: hex_rgb(0x0b0b0d),
            secondary: hex_rgb(0x1c1c21),
            muted: hex_rgb(0x1c1c22),
            muted_foreground: hex_rgb(0xa8a5b5),
            accent: hex_rgb(0x1d1d23),
            brand: hex_rgb(0x9391fe),
            brand_soft: hex_rgba(0x9391fe, 0.14),
            selection_fill: hex_rgba(0x9391fe, 0.34),
            destructive: hex_rgb(0xff6b6b),
            border: hex_rgba(0xffffff, 0.08),
            input: hex_rgba(0xffffff, 0.10),
            box_edge: hex_rgb(0x807e8a),
            ring: hex_rgb(0x9391fe),
            sidebar: hex_rgb(0x101013),
            sidebar_accent: hex_rgb(0x1c1c22),
            sidebar_border: hex_rgba(0xffffff, 0.07),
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

/// A plugin's palette color in the appearance `ctx` draws with: Noura's
/// semantic accent colors, tuned lighter in the dark appearance.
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

/// Relative luminance of an opaque sRGB color per WCAG 2.1.
fn relative_luminance(color: Color32) -> f32 {
    let linear = |channel: u8| {
        let srgb = channel as f32 / 255.0;
        if srgb <= 0.04045 {
            srgb / 12.92
        } else {
            ((srgb + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

/// Choose dark ink (`#16161a`) or white for higher WCAG contrast on `bg`.
pub fn contrast_ink(bg: Color32) -> Color32 {
    const DARK_INK: Color32 = hex_rgb(0x16161a);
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

/// Contrasting ink color for text or icons drawn over [`plugin_color`].
pub fn plugin_color_ink(ctx: &egui::Context, color: app_core::PluginColor) -> Color32 {
    contrast_ink(plugin_color(ctx, color))
}

/// Base radius unit: 10 px.
const RADIUS: f32 = 10.0;

/// Noura design system's radius scale, `RADIUS * scale`.
pub fn radius(scale: f32) -> CornerRadius {
    CornerRadius::same((RADIUS * scale).round() as u8)
}

/// Corner radius for modals and dialogs (12 px).
pub fn modal_radius() -> CornerRadius {
    CornerRadius::same(12)
}

/// Corner radius for menus and popovers (12 px).
pub fn menu_radius() -> CornerRadius {
    CornerRadius::same(12)
}

/// Corner radius for cards and elevated surfaces (10 px).
pub fn card_radius() -> CornerRadius {
    CornerRadius::same(10)
}

/// Corner radius for default controls, inputs, and buttons (8 px).
pub fn control_radius() -> CornerRadius {
    CornerRadius::same(8)
}

/// Corner radius for small controls, badges, and callouts (6 px).
pub fn control_sm_radius() -> CornerRadius {
    CornerRadius::same(6)
}

/// Pill corner radius (18 px) for badges, toggle tracks, and avatars.
pub fn pill() -> CornerRadius {
    radius(1.8)
}

/// Outer corner radius for a focus halo painted around a control with `corner`.
pub fn focus_halo_radius(corner: CornerRadius) -> CornerRadius {
    CornerRadius {
        nw: corner.nw.saturating_add(2),
        ne: corner.ne.saturating_add(2),
        sw: corner.sw.saturating_add(2),
        se: corner.se.saturating_add(2),
    }
}

/// Drop shadow for modals and dialogs, stronger in dark mode so elevation reads
/// against deep backgrounds.
pub fn modal_shadow(dark: bool) -> Shadow {
    Shadow {
        offset: [0, 20],
        blur: 25,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 112 } else { 28 }),
    }
}

/// Drop shadow for menus and popovers, stronger in dark mode so elevation reads
/// against deep backgrounds.
pub fn popup_shadow(dark: bool) -> Shadow {
    Shadow {
        offset: [0, 10],
        blur: 15,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 96 } else { 26 }),
    }
}

/// Subtle drop shadow for elevated surfaces in Noura's design system.
pub fn surface_shadow(dark: bool) -> Shadow {
    if dark {
        Shadow {
            offset: [0, 2],
            blur: 6,
            spread: 0,
            color: Color32::from_black_alpha(38),
        }
    } else {
        Shadow {
            offset: [0, 2],
            blur: 4,
            spread: 0,
            color: Color32::from_black_alpha(8),
        }
    }
}

/// Drop shadow for the cards in the window's corner, stronger in dark mode so
/// elevation reads against deep backgrounds.
pub fn toast_shadow(dark: bool) -> Shadow {
    Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 96 } else { 26 }),
    }
}

/// Elevated surface card frame with hairline border, 16 px padding, and soft shadow.
pub fn card_frame(ctx: &egui::Context) -> Frame {
    let palette = Palette::of(ctx);
    let dark = ctx.theme() == Theme::Dark;
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(HAIRLINE, palette.border))
        .corner_radius(card_radius())
        .inner_margin(margin(SPACE_16))
        .shadow(surface_shadow(dark))
}

/// Corner card frame for the window's corner, with card surface, hairline border, 16 px padding, and soft shadow.
pub fn toast_frame(ctx: &egui::Context) -> Frame {
    let palette = Palette::of(ctx);
    let dark = ctx.theme() == Theme::Dark;
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(HAIRLINE, palette.border))
        .corner_radius(card_radius())
        .inner_margin(margin(SPACE_16))
        .shadow(toast_shadow(dark))
}

/// Modal container frame with popover surface, hairline border, and adaptive modal shadow.
pub fn modal_frame(ctx: &egui::Context) -> Frame {
    let palette = Palette::of(ctx);
    let dark = ctx.theme() == Theme::Dark;
    Frame::new()
        .fill(palette.popover)
        .stroke(Stroke::new(HAIRLINE, palette.border))
        .corner_radius(modal_radius())
        .shadow(modal_shadow(dark))
}

/// Popover and menu frame with 4 px padding, hairline border, and adaptive popup shadow.
pub fn popover_frame(ctx: &egui::Context) -> Frame {
    let palette = Palette::of(ctx);
    let dark = ctx.theme() == Theme::Dark;
    Frame::new()
        .fill(palette.popover)
        .stroke(Stroke::new(HAIRLINE, palette.border))
        .corner_radius(menu_radius())
        .inner_margin(margin(SPACE_4))
        .shadow(popup_shadow(dark))
}

/// Whether animations should be suppressed (`style.animation_time <= 0.0`).
pub fn prefers_reduced_motion(ctx: &egui::Context) -> bool {
    ctx.global_style().animation_time <= 0.0
}

/// Returns `0.0` when reduced motion is enabled, otherwise `seconds`.
pub fn anim_time(ctx: &egui::Context, seconds: f32) -> f32 {
    if prefers_reduced_motion(ctx) {
        0.0
    } else {
        seconds
    }
}

/// The UI type scale: supporting (12 px), body (14 px), title (16 px) and
/// subheading (18 px).
pub const SUPPORTING_SIZE: f32 = 12.0;
pub const BODY_SIZE: f32 = 14.0;
pub const TITLE_SIZE: f32 = 16.0;
pub const SUBHEADING_SIZE: f32 = 18.0;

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
/// The three icon sizes.
pub const ICON_XS: f32 = 12.0;
pub const ICON_SMALL: f32 = 16.0;
pub const ICON: f32 = 20.0;

/// The height of a menu's row. Rows sit edge to edge, so the menu's
/// rhythm is its rows' and nothing between them.
pub const MENU_ROW: f32 = 28.0;

/// Tracking for interface text `size` points high, in points. Body sizes
/// keep the font's own spacing; titles from 18 points tighten as they
/// grow, since letters drawn large read too far apart.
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
    let corner = CornerRadius::same(
        (menu_radius().nw - roles.inset_popover as u8).min((MENU_ROW / 2.0) as u8),
    );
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

/// The weights Noura's design system uses for labels and titles:
/// regular, medium, and semibold.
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

fn editor_theme(dark_mode: bool, palette: Palette) -> editor_egui::EditorTheme {
    editor_egui::EditorTheme {
        dark_mode,
        background: palette.background,
        foreground: palette.foreground,
        muted_foreground: palette.muted_foreground,
        muted: palette.muted,
        popover: palette.popover,
        border: palette.border,
        brand: palette.brand,
        brand_soft: palette.brand_soft,
        selection_bg: palette.selection_fill,
        destructive: palette.destructive,
    }
}

/// Install the interface font, the light and dark styles, and follow the
/// system appearance
/// until the app applies this device's choice. egui's own zoom keys stay
/// off: zoom steps through `app-core`'s levels instead.
pub fn install(ctx: &egui::Context) {
    let light = Palette::light();
    let dark = Palette::dark();
    ctx.set_fonts(crate::fonts::definitions());
    ctx.set_style_of(Theme::Light, style(light, Visuals::light()));
    ctx.set_style_of(Theme::Dark, style(dark, Visuals::dark()));
    editor_egui::set_theme(ctx, editor_theme(false, light));
    editor_egui::set_theme(ctx, editor_theme(true, dark));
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
    visuals.window_stroke = Stroke::new(HAIRLINE, palette.border);
    // Dialogs and menus take Noura's elevated popover shapes: 12 px corners,
    // a hairline border and a soft shadow.
    visuals.window_corner_radius = modal_radius();
    visuals.menu_corner_radius = menu_radius();
    visuals.window_shadow = modal_shadow(visuals.dark_mode);
    visuals.popup_shadow = popup_shadow(visuals.dark_mode);
    visuals.extreme_bg_color = palette.background;
    visuals.faint_bg_color = palette.muted;
    visuals.code_bg_color = palette.muted;
    visuals.error_fg_color = palette.destructive;
    visuals.hyperlink_color = palette.brand;
    visuals.selection.bg_fill = palette.selection_fill;
    visuals.selection.stroke = Stroke::new(HAIRLINE, palette.foreground);

    visuals.text_edit_bg_color = Some(palette.control);
    let widgets = &mut visuals.widgets;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = control_radius();
        state.fg_stroke = Stroke::new(HAIRLINE, palette.foreground);
        state.bg_stroke = Stroke::new(HAIRLINE, palette.border);
        state.expansion = 0.0;
    }
    widgets.noninteractive.bg_fill = palette.background;
    widgets.noninteractive.weak_bg_fill = palette.background;
    widgets.inactive.bg_fill = palette.control;
    widgets.inactive.weak_bg_fill = palette.control;
    widgets.hovered.bg_fill = palette.control_hover;
    widgets.hovered.weak_bg_fill = palette.control_hover;
    widgets.active.bg_fill = palette.control_hover;
    widgets.active.weak_bg_fill = palette.control_hover;
    widgets.active.bg_stroke = Stroke::new(HAIRLINE, palette.ring);
    widgets.open.bg_fill = palette.accent;
    widgets.open.weak_bg_fill = palette.accent;

    style.visuals = visuals;
    style
}

/// Noura design system's text fields: elevated control surface with a hairline
/// border at rest, and a brand stroke with a soft 3 px halo while active.
struct Fields;

impl StyleProvider<TextEditStyle> for Fields {
    fn style(&mut self, args: &StyleArgs<'_>) -> TextEditStyle {
        let mut style: TextEditStyle = DefaultStyle.style(args);
        let palette = if args.style.visuals.dark_mode {
            Palette::dark()
        } else {
            Palette::light()
        };
        style.atom_layout.align2 = Some(egui::Align2::LEFT_CENTER);
        let frame = &mut style.atom_layout.frame;
        frame.corner_radius = control_radius();
        // Text sits centered in the field's height unless a custom margin is set.
        if frame.inner_margin == Margin::ZERO {
            frame.inner_margin = margin_xy(SPACE_12, centered(CONTROL_HEIGHT, ICON));
        }
        if frame.fill != Color32::TRANSPARENT {
            frame.fill = palette.control;
            if args.state == WidgetState::Active {
                frame.stroke = Stroke::new(HAIRLINE, palette.brand);
                frame.shadow = Shadow {
                    offset: [0, 0],
                    blur: 0,
                    spread: 3,
                    color: palette.brand.gamma_multiply(0.3),
                };
            } else {
                frame.stroke = Stroke::new(HAIRLINE, palette.input);
            }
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

    /// Noura's light and dark design tokens resolve to the adopted sRGB
    /// and alpha values.
    #[test]
    fn noura_palette_tokens_match_design_system_values() {
        let light = Palette::light();
        assert_eq!(light.background, hex_rgb(0xfafafa));
        assert_eq!(light.sidebar, hex_rgb(0xf8f8fa));
        assert_eq!(light.surface, hex_rgb(0xffffff));
        assert_eq!(light.popover, hex_rgb(0xf7f7fa));
        assert_eq!(light.control, hex_rgb(0xffffff));
        assert_eq!(light.control_hover, hex_rgb(0xf4f4f8));
        assert_eq!(light.foreground, hex_rgb(0x211d1d));
        assert_eq!(light.primary, hex_rgb(0x16161a));
        assert_eq!(light.primary_foreground, hex_rgb(0xffffff));
        assert_eq!(light.secondary, hex_rgb(0xffffff));
        assert_eq!(light.muted, hex_rgb(0xf4f4f7));
        assert_eq!(light.muted_foreground, hex_rgb(0x636161));
        assert_eq!(light.accent, hex_rgb(0xf0f0f5));
        assert_eq!(light.sidebar_accent, hex_rgb(0xececf2));
        assert_eq!(light.brand, hex_rgb(0x6663d8));
        assert_eq!(light.brand_soft, hex_rgba(0x6663d8, 0.10));
        assert_eq!(light.ring, hex_rgb(0x6663d8));
        assert_eq!(light.border, hex_rgba(0x211d1d, 0.08));
        assert_eq!(light.sidebar_border, hex_rgba(0x211d1d, 0.07));
        assert_eq!(light.input, hex_rgba(0x211d1d, 0.10));
        assert_eq!(light.destructive, hex_rgb(0xd92d20));

        let dark = Palette::dark();
        assert_eq!(dark.background, hex_rgb(0x0b0b0d));
        assert_eq!(dark.sidebar, hex_rgb(0x101013));
        assert_eq!(dark.surface, hex_rgb(0x16161b));
        assert_eq!(dark.popover, hex_rgb(0x0f0f13));
        assert_eq!(dark.control, hex_rgb(0x1c1c21));
        assert_eq!(dark.control_hover, hex_rgb(0x24242b));
        assert_eq!(dark.foreground, hex_rgb(0xf6f7f4));
        assert_eq!(dark.primary, hex_rgb(0xf6f7f4));
        assert_eq!(dark.primary_foreground, hex_rgb(0x0b0b0d));
        assert_eq!(dark.secondary, hex_rgb(0x1c1c21));
        assert_eq!(dark.muted, hex_rgb(0x1c1c22));
        assert_eq!(dark.muted_foreground, hex_rgb(0xa8a5b5));
        assert_eq!(dark.accent, hex_rgb(0x1d1d23));
        assert_eq!(dark.sidebar_accent, hex_rgb(0x1c1c22));
        assert_eq!(dark.brand, hex_rgb(0x9391fe));
        assert_eq!(dark.brand_soft, hex_rgba(0x9391fe, 0.14));
        assert_eq!(dark.ring, hex_rgb(0x9391fe));
        assert_eq!(dark.border, hex_rgba(0xffffff, 0.08));
        assert_eq!(dark.sidebar_border, hex_rgba(0xffffff, 0.07));
        assert_eq!(dark.input, hex_rgba(0xffffff, 0.10));
        assert_eq!(dark.destructive, hex_rgb(0xff6b6b));
    }

    #[test]
    fn translucent_tokens_keep_their_alpha() {
        assert_eq!(
            oklch_alpha(1.0, 0.0, 0.0, 0.10),
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        );
        assert_eq!(Palette::light().brand_soft.a(), 26);
        assert_eq!(Palette::light().selection_fill.a(), 61);
        assert_eq!(Palette::light().border.a(), 20);
        assert_eq!(Palette::light().sidebar_border.a(), 18);
        assert_eq!(Palette::light().input.a(), 26);
        assert_eq!(Palette::dark().brand_soft.a(), 36);
        assert_eq!(Palette::dark().selection_fill.a(), 87);
        assert_eq!(Palette::dark().border.a(), 20);
        assert_eq!(Palette::dark().sidebar_border.a(), 18);
        assert_eq!(Palette::dark().input.a(), 26);
    }

    #[test]
    fn selection_fill_is_wired_without_changing_brand_soft() {
        let light = Palette::light();
        let dark = Palette::dark();
        assert_eq!(
            style(light, Visuals::light()).visuals.selection.bg_fill,
            light.selection_fill
        );
        assert_eq!(
            style(dark, Visuals::dark()).visuals.selection.bg_fill,
            dark.selection_fill
        );
        assert_eq!(
            editor_theme(false, light).selection_bg,
            light.selection_fill
        );
        assert_eq!(editor_theme(true, dark).selection_bg, dark.selection_fill);
        assert_eq!(editor_theme(false, light).brand_soft, light.brand_soft);
        assert_eq!(editor_theme(true, dark).brand_soft, dark.brand_soft);
        assert!(light.selection_fill.a() > light.brand_soft.a());
        assert!(dark.selection_fill.a() > dark.brand_soft.a());
    }

    #[test]
    fn semantic_radii_and_scale_match_design_system() {
        assert_eq!(
            [
                control_sm_radius(),
                control_radius(),
                card_radius(),
                menu_radius(),
                modal_radius(),
                pill(),
            ],
            [6, 8, 10, 12, 12, 18].map(CornerRadius::same)
        );
        assert_eq!(
            [radius(0.6), radius(0.8), radius(1.0), radius(1.4), pill()],
            [6, 8, 10, 14, 18].map(CornerRadius::same)
        );
    }

    #[test]
    fn surface_frames_and_menu_style_use_design_tokens() {
        let ctx = egui::Context::default();
        install(&ctx);

        ctx.set_theme(Theme::Light);
        let light = Palette::light();
        let light_card = card_frame(&ctx);
        assert_eq!(light_card.fill, light.surface);
        assert_eq!(light_card.corner_radius, card_radius());
        assert_eq!(light_card.stroke, Stroke::new(HAIRLINE, light.border));
        assert_eq!(light_card.shadow, surface_shadow(false));

        let light_modal = modal_frame(&ctx);
        assert_eq!(light_modal.fill, light.popover);
        assert_eq!(light_modal.corner_radius, modal_radius());
        assert_eq!(light_modal.stroke, Stroke::new(HAIRLINE, light.border));
        assert_eq!(light_modal.shadow, modal_shadow(false));

        let light_popover = popover_frame(&ctx);
        assert_eq!(light_popover.fill, light.popover);
        assert_eq!(light_popover.corner_radius, menu_radius());
        assert_eq!(light_popover.inner_margin, margin(SPACE_4));
        assert_eq!(light_popover.shadow, popup_shadow(false));

        ctx.set_theme(Theme::Dark);
        let dark = Palette::dark();
        let dark_card = card_frame(&ctx);
        assert_eq!(dark_card.fill, dark.surface);
        assert_eq!(dark_card.shadow, surface_shadow(true));
        assert_eq!(modal_frame(&ctx).shadow, modal_shadow(true));
        assert_eq!(popover_frame(&ctx).shadow, popup_shadow(true));
        assert!(modal_shadow(true).color.a() > modal_shadow(false).color.a());
        assert!(popup_shadow(true).color.a() > popup_shadow(false).color.a());

        let mut menu = Style::default();
        menu_style(&mut menu);
        assert_eq!(
            menu.visuals.widgets.inactive.corner_radius,
            CornerRadius::same(8)
        );
        assert_eq!(tracking(BODY_SIZE), 0.0);
        assert!(tracking(LARGE_TITLE_SIZE) < 0.0);
    }

    #[test]
    fn an_unchecked_box_and_a_switch_that_s_off_stand_out_on_every_surface() {
        for palette in [Palette::light(), Palette::dark()] {
            let edge = relative_luminance(palette.box_edge);
            let off = relative_luminance(crate::common::switch_off(&palette));
            let thumb = 1.05 / (off + 0.05);
            assert!(thumb >= 3.0, "the thumb on a switch that's off: {thumb}");
            // A row's fill mixes in up to this much of the text's color
            // while it's selected and pressed.
            let pressed = |fill| crate::common::mix(fill, palette.foreground, 0.06);
            for surface in [
                palette.background,
                palette.surface,
                palette.popover,
                palette.sidebar,
                palette.control,
                palette.control_hover,
                palette.muted,
                palette.accent,
                palette.sidebar_accent,
                pressed(palette.accent),
                pressed(palette.sidebar_accent),
            ] {
                let behind = relative_luminance(surface);
                for ink in [edge, off] {
                    let ratio = (ink.max(behind) + 0.05) / (ink.min(behind) + 0.05);
                    assert!(ratio >= 3.0, "{ratio} on {surface:?}");
                }
            }
        }
    }

    #[test]
    fn contrast_ink_and_plugin_color_ink_pick_higher_contrast() {
        let dark_ink = hex_rgb(0x16161a);
        assert_eq!(contrast_ink(Color32::BLACK), Color32::WHITE);
        assert_eq!(contrast_ink(Color32::WHITE), dark_ink);
        assert_eq!(contrast_ink(Palette::light().brand), Color32::WHITE);

        let ctx = egui::Context::default();
        for theme in [Theme::Light, Theme::Dark] {
            ctx.set_theme(theme);
            for color in [
                app_core::PluginColor::Yellow,
                app_core::PluginColor::Orange,
                app_core::PluginColor::Green,
            ] {
                assert_eq!(plugin_color_ink(&ctx, color), dark_ink);
            }
            for color in [
                app_core::PluginColor::Red,
                app_core::PluginColor::Orange,
                app_core::PluginColor::Yellow,
                app_core::PluginColor::Green,
                app_core::PluginColor::Blue,
                app_core::PluginColor::Purple,
                app_core::PluginColor::Brown,
                app_core::PluginColor::Gray,
            ] {
                let bg = plugin_color(&ctx, color);
                let chosen = plugin_color_ink(&ctx, color);
                let bg_l = relative_luminance(bg);
                let chosen_l = relative_luminance(chosen);
                let other = if chosen == Color32::WHITE {
                    dark_ink
                } else {
                    Color32::WHITE
                };
                let other_l = relative_luminance(other);
                let chosen_ratio = (bg_l.max(chosen_l) + 0.05) / (bg_l.min(chosen_l) + 0.05);
                let other_ratio = (bg_l.max(other_l) + 0.05) / (bg_l.min(other_l) + 0.05);
                assert!(chosen_ratio >= other_ratio, "{theme:?} {color:?}");
            }
        }
    }

    #[test]
    fn reduced_motion_and_focus_halo_radius_helpers() {
        let ctx = egui::Context::default();
        install(&ctx);
        assert!(!prefers_reduced_motion(&ctx));
        assert_eq!(anim_time(&ctx, 0.2), 0.2);

        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        assert!(prefers_reduced_motion(&ctx));
        assert_eq!(anim_time(&ctx, 0.2), 0.0);

        assert_eq!(focus_halo_radius(control_radius()), CornerRadius::same(10));
        assert_eq!(
            focus_halo_radius(CornerRadius {
                nw: 0,
                ne: 6,
                sw: 18,
                se: 255,
            }),
            CornerRadius {
                nw: 2,
                ne: 8,
                sw: 20,
                se: 255,
            }
        );
    }

    #[test]
    fn fields_use_input_border_and_preserve_nonzero_margin() {
        let ctx = egui::Context::default();
        install(&ctx);
        for (theme, palette) in [
            (Theme::Light, Palette::light()),
            (Theme::Dark, Palette::dark()),
        ] {
            ctx.set_theme(theme);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let classes = egui::class::Classes::default();
                let resolved: TextEditStyle =
                    ui.widget_style(egui::Id::unique("field-test"), &classes);
                assert_eq!(
                    resolved.atom_layout.frame.stroke,
                    Stroke::new(HAIRLINE, palette.input)
                );
                assert_eq!(
                    resolved.atom_layout.frame.inner_margin,
                    Margin::symmetric(11, 5)
                );
            });
            output.textures_delta.clear();
        }
    }
}
