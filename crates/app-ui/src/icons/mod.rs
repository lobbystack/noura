//! Noura's interface icons: Heroicons on a 24-unit grid, using the outline
//! style when inactive and the solid style when active (plus a geometric
//! circle ring for the orb that fills solid when active). Each icon renders
//! once per size and stays as a texture, tinted where it draws.

mod heroicons;

use std::{collections::HashMap, sync::Arc};

use egui::{
    Color32, ColorImage, Context, Id, Painter, Rect, TextureHandle, TextureOptions,
    emath::GuiRounding as _, pos2,
};
use resvg::{tiny_skia, usvg};

/// An icon's outline and solid SVG elements on a 24-unit grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Icon {
    name: &'static str,
    glyph: heroicons::Glyph,
    solid: bool,
}

impl Icon {
    /// The SVG elements of its outline, or of its solid form when `filled`,
    /// for a picture that draws several icons at once.
    pub(crate) fn elements(self, filled: bool) -> String {
        let elements = if filled {
            self.glyph.solid
        } else {
            self.glyph.outline
        };
        elements.concat()
    }
}

/// The icon of a page of `kind`: the kernel's Files page and
/// the plugins Noura ships have their own, and another plugin's has none.
pub(crate) fn of_kind(kind: app_core::PageKind) -> Option<Icon> {
    use app_core::PageKind;
    Some(match kind {
        PageKind::Files => FILES,
        PageKind::Tasks => TASKS,
        PageKind::Calendar => CALENDAR,
        PageKind::Projects => PROJECTS,
        PageKind::Chat => CHAT,
        PageKind::Orbs => AI,
        PageKind::Graph => GRAPH,
        PageKind::Speech => BROADCAST,
        PageKind::Other => return None,
    })
}

/// The icon of the page `page_id`, or `None` for another plugin's page
/// whose manifest names no icon.
pub(crate) fn of_page(app: &app_core::App, page_id: &str) -> Option<Icon> {
    of_kind(app_core::PageKind::of_page(page_id))
        .or_else(|| app.plugin_frame().icon(page_id).map(of_manifest))
}

/// The icon a plugin's manifest names.
pub(crate) fn of_manifest(icon: app_core::PageIcon) -> Icon {
    use app_core::PageIcon;
    match icon {
        PageIcon::Book => BOOK,
        PageIcon::Calculator => CALCULATOR,
        PageIcon::Chart => CHART,
        PageIcon::Clock => CLOCK,
        PageIcon::Done => DONE,
        PageIcon::Folder => FOLDER,
        PageIcon::Heart => HEART,
        PageIcon::Image => IMAGE,
        PageIcon::Link => PLUGS_CONNECTED,
        PageIcon::Moon => MOON,
        PageIcon::Note => NOTE,
        PageIcon::Person => USER_CIRCLE,
        PageIcon::Star => STAR,
        PageIcon::Sun => SUN,
    }
}

macro_rules! icons {
    ($($name:ident => $glyph:ident $(, $solid:expr)?;)*) => {
        $(pub(crate) const $name: Icon = Icon {
            name: stringify!($name),
            glyph: heroicons::$glyph,
            solid: false $(|| $solid)?,
        };)*
    };
}

icons! {
    FILES => DOCUMENT_DUPLICATE;
    TASKS => CLIPBOARD_DOCUMENT_CHECK;
    CALENDAR => CALENDAR;
    // Noura's custom Specular Orb icon.
    AI => ORB;
    PROJECTS => VIEW_COLUMNS;
    SEARCH => MAGNIFYING_GLASS;
    GRAPH => SHARE;
    SETTINGS => COG_6_TOOTH;
    INTERFACE => VIEW_COLUMNS;
    FOLDER => FOLDER;
    FOLDER_OPEN => FOLDER_OPEN;
    NOTE => DOCUMENT_TEXT;
    PDF => DOCUMENT;
    IMAGE => PHOTO;
    CARET_RIGHT => CHEVRON_RIGHT;
    CARET_DOWN => CHEVRON_DOWN;
    NEW_NOTE => PENCIL_SQUARE;
    NEW_FOLDER => FOLDER_PLUS;
    COLLAPSE => CHEVRON_UP_DOWN;
    DONE => CHECK_CIRCLE;
    PLUS => PLUS;
    CLOSE => X_MARK;
    CARET_LEFT => CHEVRON_LEFT;
    CALENDAR_BLANK => CALENDAR;
    TEXT_AA => SWATCH;
    KEYBOARD => COMMAND_LINE;
    USER_CIRCLE => USER_CIRCLE;
    FOLDER_SIMPLE => FOLDER;
    PUZZLE_PIECE => PUZZLE_PIECE;
    PLUGS_CONNECTED => LINK;
    ARROWS_CLOCKWISE => ARROW_PATH;
    INFO => INFORMATION_CIRCLE;
    SUN => SUN;
    MOON => MOON;
    DESKTOP => COMPUTER_DESKTOP;
    ARROW_UP_RIGHT => ARROW_UP_RIGHT;
    COPY => DOCUMENT_DUPLICATE;
    CHECK => CHECK;
    WARNING => EXCLAMATION_TRIANGLE;
    CIRCLE => CIRCLE, true;
    CIRCLE_ARROW_DOWN => CIRCLE_ARROW_DOWN;
    FILE => DOCUMENT;
    SEND => PAPER_AIRPLANE;
    MORE => ELLIPSIS_HORIZONTAL;
    TRASH => TRASH;
    STOP => STOP;
    SPINNER => ARROW_PATH;
    BACK => ARROW_LEFT;
    FAILED => X_CIRCLE;
    KEY => KEY;
    DOWNLOAD => ARROW_DOWN_TRAY;
    TRANSLATE => LANGUAGE;
    BROADCAST => SIGNAL;
    CHAT => CHAT_BUBBLE_LEFT;
    MICROPHONE => MICROPHONE;
    BOOK => BOOK_OPEN;
    CALCULATOR => CALCULATOR;
    CHART => CHART_BAR;
    CLOCK => CLOCK;
    HEART => HEART;
    STAR => STAR;
    BELL => BELL;
}

/// Draw `icon` in `rect`, in `color`, filled when `filled`, centred and
/// on the pixel grid: each of the texture's pixels covers one screen pixel,
/// where an icon that started half a pixel in would draw soft and dim.
pub(crate) fn paint(painter: &Painter, icon: Icon, rect: Rect, color: Color32, filled: bool) {
    let pixels_per_point = painter.pixels_per_point();
    let side = (rect.width().min(rect.height()) * pixels_per_point).round() as u32;
    let Some(texture) = texture(painter.ctx(), icon, filled, side) else {
        return;
    };
    let size = egui::Vec2::splat(side as f32 / pixels_per_point);
    let corner = (rect.center() - size / 2.0).round_to_pixels(pixels_per_point);
    let square = Rect::from_min_size(corner, size);
    painter.image(
        texture.id(),
        square,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        color,
    );
}

type Cache = Arc<egui::mutex::Mutex<HashMap<(&'static str, bool, u32), TextureHandle>>>;

fn texture(ctx: &Context, icon: Icon, filled: bool, side: u32) -> Option<TextureHandle> {
    if side == 0 {
        return None;
    }
    let cache: Cache = ctx.data_mut(|data| data.get_temp_mut_or_default::<Cache>(Id::NULL).clone());
    let key = (icon.name, filled, side);
    if let Some(texture) = cache.lock().get(&key) {
        return Some(texture.clone());
    }
    let image = render(icon.glyph, filled, icon.solid, side)?;
    let texture = ctx.load_texture(
        format!("icon-{}-{filled}-{side}", icon.name),
        image,
        TextureOptions::LINEAR,
    );
    cache.lock().insert(key, texture.clone());
    Some(texture)
}

/// Render `glyph` white on a transparent square `side` pixels wide.
fn render(glyph: heroicons::Glyph, filled: bool, solid: bool, side: u32) -> Option<ColorImage> {
    let svg = if !filled {
        let body = glyph.outline.join("");
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
        )
    } else if solid {
        let body = glyph.solid.join("");
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="white" stroke="white" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
        )
    } else {
        let body = glyph.solid.join("");
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="white" stroke="none">{body}</svg>"#
        )
    };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
    let scale = side as f32 / 24.0;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(ColorImage::from_rgba_premultiplied(
        [side as usize, side as usize],
        pixmap.data(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rail, the side panel's menus and the plugin list draw a page
    /// with the same icon, chosen by its plugin, so a third-party page
    /// whose ID holds a shipped page's name keeps its own symbol.
    #[test]
    fn a_page_s_icon_follows_its_plugin() {
        let of_page = |id| of_kind(app_core::PageKind::of_page(id));
        assert_eq!(of_page(app_core::FILES_PAGE), Some(FILES));
        assert_eq!(of_page("plugin:tasks:tasks"), Some(TASKS));
        assert_eq!(of_page("plugin:calendar:calendar"), Some(CALENDAR));
        assert_eq!(of_page("plugin:acme:tasks"), None);
        assert_eq!(of_page("plugin:my-tasks:board"), None);
    }

    /// No other plugin can wear the icon of a page Noura ships.
    #[test]
    fn a_manifest_s_icon_is_never_a_shipped_page_s() {
        for icon in app_core::PageIcon::ALL {
            for shipped in [FILES, TASKS, CALENDAR, PROJECTS, CHAT, AI, BROADCAST] {
                assert_ne!(of_manifest(icon).glyph, shipped.glyph, "{icon:?}");
            }
        }
    }

    #[test]
    fn every_icon_renders_something_in_both_forms() {
        for icon in [
            FILES,
            TASKS,
            CALENDAR,
            AI,
            PROJECTS,
            SEARCH,
            SETTINGS,
            FOLDER,
            FOLDER_OPEN,
            NOTE,
            PDF,
            IMAGE,
            CARET_RIGHT,
            CARET_DOWN,
            NEW_NOTE,
            NEW_FOLDER,
            COLLAPSE,
            DONE,
            PLUS,
            CLOSE,
            CARET_LEFT,
            CALENDAR_BLANK,
            TEXT_AA,
            KEYBOARD,
            USER_CIRCLE,
            FOLDER_SIMPLE,
            PUZZLE_PIECE,
            PLUGS_CONNECTED,
            ARROWS_CLOCKWISE,
            INFO,
            SUN,
            MOON,
            DESKTOP,
            ARROW_UP_RIGHT,
            COPY,
            CHECK,
            WARNING,
            CIRCLE,
            CIRCLE_ARROW_DOWN,
            FILE,
            SEND,
            MORE,
            TRASH,
            STOP,
            SPINNER,
            BACK,
            FAILED,
            KEY,
            DOWNLOAD,
            TRANSLATE,
            BROADCAST,
            CHAT,
            MICROPHONE,
            BOOK,
            CALCULATOR,
            CHART,
            CLOCK,
            HEART,
            STAR,
            BELL,
        ] {
            for filled in [false, true] {
                let image = render(icon.glyph, filled, icon.solid, 24).expect(icon.name);
                assert!(
                    image.pixels.iter().any(|pixel| pixel.a() > 0),
                    "{} (filled={filled})",
                    icon.name
                );
            }
        }
        let regular_ai = render(AI.glyph, false, AI.solid, 24).expect("AI regular");
        let filled_ai = render(AI.glyph, true, AI.solid, 24).expect("AI filled");
        let opaque =
            |image: &ColorImage| image.pixels.iter().filter(|pixel| pixel.a() > 200).count();
        assert!(opaque(&filled_ai) > opaque(&regular_ai));

        let regular_tasks = render(TASKS.glyph, false, TASKS.solid, 24).expect("TASKS regular");
        let filled_tasks = render(TASKS.glyph, true, TASKS.solid, 24).expect("TASKS filled");
        assert_ne!(regular_tasks.pixels, filled_tasks.pixels);
    }
}
