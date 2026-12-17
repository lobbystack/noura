//! Noura's interface icons: Phosphor's outlines, filled for the page you
//! are on. Each icon renders once per size and stays as a texture, tinted
//! where it draws.

mod phosphor;

use std::{collections::HashMap, sync::Arc};

use egui::{
    Color32, ColorImage, Context, Id, Painter, Rect, TextureHandle, TextureOptions,
    emath::GuiRounding as _, pos2,
};
use resvg::{tiny_skia, usvg};

/// An icon, as its outline and its filled form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Icon {
    name: &'static str,
    regular: &'static [&'static str],
    fill: &'static [&'static str],
}

/// The icon of a page or plugin of `kind`: the kernel's Files page and
/// the plugins Noura ships have their own, and another plugin's has none.
pub(crate) fn of_kind(kind: app_core::PageKind) -> Option<Icon> {
    use app_core::PageKind;
    Some(match kind {
        PageKind::Files => FILES,
        PageKind::Tasks => TASKS,
        PageKind::Calendar => CALENDAR,
        PageKind::Projects => PROJECTS,
        PageKind::Ai => AI,
        PageKind::Speech => BROADCAST,
        PageKind::Other => return None,
    })
}

/// The icon of the page `page_id`, or `None` for another plugin's page.
pub(crate) fn of_page(page_id: &str) -> Option<Icon> {
    of_kind(app_core::PageKind::of_page(page_id))
}

macro_rules! icons {
    ($($name:ident => $regular:ident, $fill:ident;)*) => {
        $(pub(crate) const $name: Icon = Icon {
            name: stringify!($name),
            regular: phosphor::$regular,
            fill: phosphor::$fill,
        };)*
    };
}

icons! {
    FILES => FILES_REGULAR, FILES_FILL;
    TASKS => CHECKS_REGULAR, CHECKS_FILL;
    CALENDAR => CALENDAR_REGULAR, CALENDAR_FILL;
    // An orb: a ring, filled while its page shows.
    AI => CIRCLE_REGULAR, CIRCLE_FILL;
    PROJECTS => FOLDER_OPEN_REGULAR, FOLDER_OPEN_FILL;
    SEARCH => MAGNIFYING_GLASS_REGULAR, MAGNIFYING_GLASS_FILL;
    SETTINGS => GEAR_SIX_REGULAR, GEAR_SIX_FILL;
    FOLDER => FOLDER_REGULAR, FOLDER_FILL;
    FOLDER_OPEN => FOLDER_OPEN_REGULAR, FOLDER_OPEN_FILL;
    NOTE => FILE_TEXT_REGULAR, FILE_TEXT_FILL;
    PDF => FILE_PDF_REGULAR, FILE_PDF_FILL;
    IMAGE => FILE_IMAGE_REGULAR, FILE_IMAGE_FILL;
    CARET_RIGHT => CARET_RIGHT_REGULAR, CARET_RIGHT_FILL;
    CARET_DOWN => CARET_DOWN_REGULAR, CARET_DOWN_FILL;
    NEW_NOTE => NOTE_PENCIL_REGULAR, NOTE_PENCIL_FILL;
    NEW_FOLDER => FOLDER_SIMPLE_PLUS_REGULAR, FOLDER_SIMPLE_PLUS_FILL;
    COLLAPSE => ARROWS_IN_LINE_VERTICAL_REGULAR, ARROWS_IN_LINE_VERTICAL_FILL;
    DONE => CHECK_CIRCLE_REGULAR, CHECK_CIRCLE_FILL;
    PLUS => PLUS_REGULAR, PLUS_FILL;
    CLOSE => X_REGULAR, X_FILL;
    CARET_LEFT => CARET_LEFT_REGULAR, CARET_LEFT_FILL;
    CALENDAR_BLANK => CALENDAR_BLANK_REGULAR, CALENDAR_BLANK_FILL;
    TEXT_AA => TEXT_AA_REGULAR, TEXT_AA_FILL;
    KEYBOARD => KEYBOARD_REGULAR, KEYBOARD_FILL;
    USER_CIRCLE => USER_CIRCLE_REGULAR, USER_CIRCLE_FILL;
    FOLDER_SIMPLE => FOLDER_SIMPLE_REGULAR, FOLDER_SIMPLE_FILL;
    PUZZLE_PIECE => PUZZLE_PIECE_REGULAR, PUZZLE_PIECE_FILL;
    PLUGS_CONNECTED => PLUGS_CONNECTED_REGULAR, PLUGS_CONNECTED_FILL;
    ARROWS_CLOCKWISE => ARROWS_CLOCKWISE_REGULAR, ARROWS_CLOCKWISE_FILL;
    INFO => INFO_REGULAR, INFO_FILL;
    SUN => SUN_REGULAR, SUN_FILL;
    MOON => MOON_REGULAR, MOON_FILL;
    DESKTOP => DESKTOP_REGULAR, DESKTOP_FILL;
    MOBILE => DEVICE_MOBILE_REGULAR, DEVICE_MOBILE_FILL;
    WEB => GLOBE_REGULAR, GLOBE_FILL;
    ARROW_UP_RIGHT => ARROW_UP_RIGHT_REGULAR, ARROW_UP_RIGHT_FILL;
    COPY => COPY_REGULAR, COPY_FILL;
    CHECK => CHECK_REGULAR, CHECK_FILL;
    WARNING => WARNING_REGULAR, WARNING_FILL;
    CIRCLE => CIRCLE_REGULAR, CIRCLE_FILL;
    FILE => FILE_REGULAR, FILE_FILL;
    SEND => PAPER_PLANE_TILT_REGULAR, PAPER_PLANE_TILT_FILL;
    MORE => DOTS_THREE_REGULAR, DOTS_THREE_FILL;
    TRASH => TRASH_REGULAR, TRASH_FILL;
    FOLDER_PLUS => FOLDER_PLUS_REGULAR, FOLDER_PLUS_FILL;
    STOP => STOP_REGULAR, STOP_FILL;
    SPINNER => SPINNER_REGULAR, SPINNER_FILL;
    BACK => ARROW_LEFT_REGULAR, ARROW_LEFT_FILL;
    FAILED => X_CIRCLE_REGULAR, X_CIRCLE_FILL;
    KEY => KEY_REGULAR, KEY_FILL;
    DOWNLOAD => DOWNLOAD_SIMPLE_REGULAR, DOWNLOAD_SIMPLE_FILL;
    TRANSLATE => TRANSLATE_REGULAR, TRANSLATE_FILL;
    BROADCAST => BROADCAST_REGULAR, BROADCAST_FILL;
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
    let image = render(if filled { icon.fill } else { icon.regular }, side)?;
    let texture = ctx.load_texture(
        format!("icon-{}-{filled}-{side}", icon.name),
        image,
        TextureOptions::LINEAR,
    );
    cache.lock().insert(key, texture.clone());
    Some(texture)
}

/// Render `paths` white on a transparent square `side` pixels wide.
fn render(paths: &[&str], side: u32) -> Option<ColorImage> {
    let body: String = paths
        .iter()
        .map(|d| format!(r#"<path d="{d}"/>"#))
        .collect();
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="white">{body}</svg>"#
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
    let scale = side as f32 / 256.0;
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
        assert_eq!(of_page(app_core::FILES_PAGE), Some(FILES));
        assert_eq!(of_page("plugin:tasks:tasks"), Some(TASKS));
        assert_eq!(of_page("plugin:calendar:calendar"), Some(CALENDAR));
        assert_eq!(of_page("plugin:acme:tasks"), None);
        assert_eq!(of_page("plugin:my-tasks:board"), None);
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
            MOBILE,
            WEB,
            ARROW_UP_RIGHT,
            COPY,
            CHECK,
            WARNING,
            CIRCLE,
            FILE,
            SEND,
            MORE,
            TRASH,
            FOLDER_PLUS,
            STOP,
            SPINNER,
            BACK,
            FAILED,
            KEY,
            DOWNLOAD,
            TRANSLATE,
            BROADCAST,
        ] {
            for paths in [icon.regular, icon.fill] {
                let image = render(paths, 24).expect(icon.name);
                assert!(
                    image.pixels.iter().any(|pixel| pixel.a() > 0),
                    "{}",
                    icon.name
                );
            }
        }
    }
}
