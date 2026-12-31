//! The image tab: the image small enough to fit the tab, or at the zoom
//! you chose, labelled with its file name. Its menu, or Command-C (Ctrl-C
//! on Windows and Linux) while it has the focus, copies the image; the
//! menu also copies its path and shows it in the file manager. A pinch
//! zooms at the pointer,
//! Zoom in, Zoom out and Actual size zoom at the middle, and an image
//! larger than the tab scrolls, as in Preview; `app-core` keeps the zoom
//! and says where to scroll. The interface zoom leaves the image's size
//! on the screen alone. `app-core` also reads the file off the UI
//! thread, and the decoders in `image_decoders` measure its bytes and
//! draw them at the screen's pixels, as they do the images in notes.

use std::{collections::HashMap, time::Instant};

use app_core::{App, ClipboardImage, ImageState, ImageZoom, TabId};
use egui::{
    Align, Color32, ColorImage, CornerRadius, CursorIcon, Frame, Id, Layout, PointerButton, Rect,
    ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2,
    WidgetInfo,
    accesskit::Role,
    emath::GuiRounding as _,
    load::{SizeHint, SizedTexture, TexturePoll},
    pos2, vec2,
};

use crate::{
    common::NodeBounds,
    icons,
    kit::{Alert, Button, MenuItem, Popover, Size, Variant, muted, paint_spinner},
    pdf_view::{ToolbarGlyph, toolbar_icon_btn, zoom_readout},
    theme::{
        HAIRLINE, ICON, Palette, ROW_HEIGHT, SPACE_4, SPACE_8, SPACE_16, margin_xy, pill,
        popup_shadow, surface_shadow,
    },
};

/// Edge length of one checkerboard tile pair (two 8 pt squares per axis).
const CHECKER_TILE: f32 = 16.0;

/// Width reserved for the floating zoom pill's Fit / Actual button.
const MODE_BUTTON_MIN_WIDTH: f32 = 64.0;

/// The zoom pill's width without its Fit / Actual button.
const PILL_REST: f32 = 152.0;

/// Maximum width of an error callout centered on the image canvas.
const ERROR_MAX_WIDTH: f32 = 360.0;

/// What each image tab's view keeps.
#[derive(Default)]
pub(crate) struct ImageViews {
    tabs: HashMap<TabId, ImageTab>,
}

#[derive(Default)]
struct ImageTab {
    /// The address egui holds the tab's bytes at.
    address: String,
    /// The last scroll `app-core` asked for that the view made.
    scrolled: u64,
    /// A copy you asked for, which waits for the image's pixels.
    copying: bool,
    /// When the current image started reading or decoding.
    waiting_since: Option<Instant>,
}

impl ImageViews {
    /// Forget the bytes of the tabs that closed.
    pub(crate) fn retain(&mut self, ctx: &egui::Context, app: &App) {
        self.tabs.retain(|tab, view| {
            let open = app.tabs().iter().any(|open| open.id() == *tab)
                || app.side_tabs().iter().any(|open| open.id() == *tab);
            if !open {
                ctx.forget_image(&view.address);
            }
            open
        });
    }
}

/// Draw the image tab `tab`. Returns `false` when the tab shows no image.
pub(crate) fn show(ui: &mut Ui, app: &mut App, views: &mut ImageViews, tab: TabId) -> bool {
    let lang = app.lang();
    let Some(image) = app.image(tab) else {
        return false;
    };
    crate::image_decoders::install(ui.ctx());
    let name = image.name().to_owned();
    let palette = Palette::of(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let view = views.tabs.entry(tab).or_default();
    let (bytes, generation) = match image.state() {
        ImageState::Reading => {
            delayed_waiting(ui, &mut view.waiting_since, &palette);
            return true;
        }
        ImageState::Failed { message } => {
            view.waiting_since = None;
            let message = app.lang().message(message).into_owned();
            failed(ui, &palette, &message);
            return true;
        }
        ImageState::Shown { bytes, generation } => (bytes.clone(), *generation),
    };
    // The decoders tell the format by the address's extension.
    let extension = name
        .rsplit_once('.')
        .map_or_else(String::new, |(_, extension)| extension.to_ascii_lowercase());
    let address = format!("bytes://noura-viewer/{generation}.{extension}");
    if view.address != address {
        if !view.address.is_empty() {
            ui.ctx().forget_image(&view.address);
        }
        view.address.clone_from(&address);
        ui.ctx().include_bytes(address.clone(), bytes);
    }
    let size = match crate::image_decoders::natural_size(ui.ctx(), &address) {
        Ok(Some(size)) => {
            view.waiting_since = None;
            size
        }
        Ok(None) => {
            delayed_waiting(ui, &mut view.waiting_since, &palette);
            return true;
        }
        Err(_) => {
            view.waiting_since = None;
            failed(ui, &palette, cant_show(crate::common::lang(ui.ctx())));
            return true;
        }
    };
    let supports_alpha = matches!(extension.as_str(), "png" | "svg" | "webp" | "gif" | "avif");
    let mut pill_action = None;
    let mut menu_choice = None;
    let mut scrolled_offset = None;
    let mut inner_rect = Rect::NOTHING;
    let mut current_zoom = ImageZoom::Fit;
    let mut current_magnification = 1.0;
    let mut canvas_area = Vec2::ZERO;
    let zoom_factor = ui.ctx().zoom_factor();
    let pixels_per_point = ui.ctx().pixels_per_point();
    let platform = app.platform();
    let path = image.path().to_owned();
    // kit-ok: image viewer canvas background
    Frame::new().fill(palette.muted).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        // The interface zoom leaves the image's size on the screen alone, as
        // it does a PDF page's.
        let area = ui.available_size();
        canvas_area = area;
        app.size_image(tab, size.into(), area.into(), zoom_factor);
        let Some(image) = app.image(tab) else {
            return;
        };
        current_zoom = image.zoom();
        current_magnification = image.magnification();
        let drawn = Vec2::from(image.drawn_size().unwrap_or(size.into()));
        let origin = Vec2::from(image.image_origin());
        let scroll = image.scroll();

        let mut scroll_area = ScrollArea::both()
            .id_salt(("image", tab))
            .auto_shrink(false);
        let jump = scroll.filter(|scroll| scroll.seq != view.scrolled);
        if let Some(scroll) = jump {
            scroll_area = scroll_area.scroll_offset(Vec2::from(scroll.offset));
        }
        // An image that fits within half a point fills the view without
        // scrolling.
        let content = vec2(
            if drawn.x <= area.x + 0.5 {
                area.x
            } else {
                drawn.x
            },
            if drawn.y <= area.y + 0.5 {
                area.y
            } else {
                drawn.y
            },
        );
        let can_pan = content.x > area.x + 0.5 || content.y > area.y + 0.5;
        let mut scope = ui.new_child(UiBuilder::new().max_rect(ui.available_rect_before_wrap()));
        if jump.is_some() {
            // The area bounds its scroll by last frame's content, and springs
            // back from past them. A zoom's scroll fits this frame's content.
            scope.spacing_mut().scroll.kinetic.rubber_band = false;
        }
        let output = scroll_area.show_viewport(&mut scope, |ui, _viewport| {
            ui.set_min_size(content);
            // The image's top left on a screen pixel, and its size in whole
            // pixels, so at its own size each of its pixels lands on one.
            let corner = (ui.max_rect().min + origin).round_to_pixels(pixels_per_point);
            let pixels = (drawn * pixels_per_point).round().max(Vec2::splat(1.0));
            let rect = Rect::from_min_size(corner, pixels / pixels_per_point);
            let sense = if can_pan {
                Sense::click_and_drag()
            } else {
                Sense::click()
            };
            let response = ui.interact(rect, ui.scope_id().with("image"), sense);
            response.widget_info(|| WidgetInfo::labeled(Role::Image, true, &name));
            if can_pan {
                if response.dragged_by(PointerButton::Primary) {
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                    ui.scroll_with_delta_animation(
                        response.drag_delta(),
                        egui::style::ScrollAnimation::none(),
                    );
                } else if response.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::Grab);
                }
            }
            if response.clicked() || response.secondary_clicked() {
                response.request_focus();
            }
            let copy_keys = response.has_focus()
                && ui.input(|input| {
                    input
                        .events
                        .iter()
                        .any(|event| matches!(event, egui::Event::Copy))
                });
            if copy_keys {
                view.copying = true;
            }
            let copy_image_label = lang.pick("Copy image", "Copier l'image", "Copiar imagen");
            let copy_path_label = lang.pick("Copy path", "Copier le chemin", "Copiar ruta");
            let reveal_label = platform.reveal_label_in(lang);
            let menu_width = [
                MenuItem::new(copy_image_label).measure(ui),
                MenuItem::new(copy_path_label).measure(ui),
                MenuItem::new(reveal_label).measure(ui),
            ]
            .into_iter()
            .fold(160.0_f32, f32::max)
            .ceil()
                + SPACE_8;
            Popover::context_menu(&response)
                .width(menu_width)
                .show(|ui| {
                    if MenuItem::new(copy_image_label)
                        .role(Role::Button)
                        .show(ui)
                        .clicked()
                    {
                        view.copying = true;
                        ui.close();
                    }
                    if MenuItem::new(copy_path_label)
                        .role(Role::Button)
                        .show(ui)
                        .clicked()
                    {
                        menu_choice = Some(MenuChoice::CopyPath);
                        ui.close();
                    }
                    if MenuItem::new(reveal_label)
                        .role(Role::Button)
                        .show(ui)
                        .clicked()
                    {
                        menu_choice = Some(MenuChoice::Reveal);
                        ui.close();
                    }
                });
            ui.painter()
                .add(surface_shadow(dark).as_shape(rect, CornerRadius::ZERO));
            let hint = SizeHint::Size {
                width: pixels.x as u32,
                height: pixels.y as u32,
                maintain_aspect_ratio: false,
            };
            match ui
                .ctx()
                .try_load_texture(&address, TextureOptions::LINEAR, hint)
            {
                Ok(TexturePoll::Ready { texture }) => {
                    if supports_alpha {
                        paint_checkerboard(ui, rect, dark);
                    }
                    egui::Image::from_texture(SizedTexture::new(texture.id, rect.size()))
                        .paint_at(ui, rect);
                }
                Ok(TexturePoll::Pending { .. }) => {
                    let spinner = Rect::from_center_size(rect.center(), Vec2::splat(ICON));
                    paint_spinner(
                        ui,
                        spinner.intersect(ui.clip_rect()),
                        palette.muted_foreground,
                    );
                }
                Err(_) => {
                    ui.put(rect.intersect(ui.clip_rect()), |ui: &mut Ui| {
                        ui.centered_and_justified(|ui| {
                            muted(ui, cant_show(crate::common::lang(ui.ctx())))
                        })
                        .response
                    });
                }
            }
            ui.painter().rect_stroke(
                rect,
                CornerRadius::ZERO,
                Stroke::new(HAIRLINE, palette.border),
                StrokeKind::Outside,
            );
        });
        ui.advance_cursor_after_rect(scope.min_rect());
        inner_rect = output.inner_rect;
        scrolled_offset = Some((
            scroll.map(|scroll| scroll.seq),
            output.state.clamped_offset(),
        ));

        if inner_rect.width() > 220.0 && inner_rect.height() > 80.0 {
            pill_action = show_zoom_pill(
                ui,
                inner_rect,
                current_zoom,
                current_magnification,
                size.into(),
                canvas_area,
                zoom_factor,
            );
        }
    });
    match menu_choice {
        Some(MenuChoice::CopyPath) => app.copy_path(&path),
        Some(MenuChoice::Reveal) => app.reveal(&path),
        None => {}
    }
    if let Some(action) = pill_action {
        match action {
            PillAction::ZoomOut => app.image_zoom_out(tab),
            PillAction::ZoomIn => app.image_zoom_in(tab),
            PillAction::ActualSize => app.image_actual_size(tab),
            PillAction::Fit(factor) => {
                app.image_zoom_by(tab, factor, [canvas_area.x * 0.5, canvas_area.y * 0.5]);
            }
        }
    }
    if view.copying {
        copy(ui, app, tab, &address, &mut view.copying);
    }
    if let Some((seq, offset)) = scrolled_offset {
        if let Some(seq) = seq {
            view.scrolled = seq;
        }
        app.image_scrolled(tab, offset.into(), view.scrolled);
    }
    // A pinch, or a scroll with Command held, zooms at the pointer.
    let zoom = ui.input(|input| input.zoom_delta());
    let pointer = ui.input(|input| input.pointer.hover_pos());
    if zoom != 1.0
        && let Some(pointer) = pointer.filter(|pointer| inner_rect.contains(*pointer))
    {
        app.image_zoom_by(tab, zoom, (pointer - inner_rect.min).into());
    }
    true
}

/// Actions offered by the floating zoom pill.
enum PillAction {
    ZoomOut,
    ZoomIn,
    ActualSize,
    Fit(f32),
}

/// Floating translucent zoom and fit pill centered near the bottom of the canvas.
fn show_zoom_pill(
    ui: &mut Ui,
    bounds: Rect,
    zoom: ImageZoom,
    magnification: f32,
    natural_size: [f32; 2],
    area: Vec2,
    zoom_factor: f32,
) -> Option<PillAction> {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let fit_mag = (area.x * zoom_factor / natural_size[0].max(f32::EPSILON))
        .min(area.y * zoom_factor / natural_size[1].max(f32::EPSILON))
        .min(1.0);
    let at_fit = zoom == ImageZoom::Fit || (magnification - fit_mag).abs() <= 0.005;
    let at_actual = (magnification - 1.0).abs() <= 0.005;
    let (mode_label, mode_enabled) = if at_fit {
        (lang.pick("Actual", "Réelle", "Real"), !at_actual)
    } else {
        (lang.pick("Fit", "Ajuster", "Ajustar"), true)
    };
    // Its label keeps its whole width in every language.
    let mode_width = Button::new(mode_label)
        .size(Size::Sm)
        .measure(ui)
        .ceil()
        .max(MODE_BUTTON_MIN_WIDTH);
    let pill_height = ROW_HEIGHT + 2.0 * SPACE_4;
    // The buttons that zoom, the percentage and the lines between take the
    // rest.
    let pill_width = (PILL_REST + mode_width).min((bounds.width() - 2.0 * SPACE_16).max(0.0));
    let pill_rect = Rect::from_center_size(
        pos2(
            bounds.center().x,
            bounds.bottom() - SPACE_16 - pill_height * 0.5,
        ),
        vec2(pill_width, pill_height),
    );
    // Keep pointer hits on the pill from focusing or panning the image underneath.
    let _ = ui.interact(
        pill_rect,
        ui.scope_id().with("image-zoom-pill"),
        Sense::click_and_drag(),
    );
    let fill = palette
        .popover
        .gamma_multiply(if dark { 0.86 } else { 0.88 });
    // kit-ok: translucent floating zoom pill
    let frame = Frame::new()
        .fill(fill)
        .stroke(Stroke::new(HAIRLINE, palette.border))
        .corner_radius(pill())
        .inner_margin(margin_xy(SPACE_8, SPACE_4))
        .shadow(popup_shadow(dark));
    let mut action = None;
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("image-zoom-pill-ui")
            .max_rect(pill_rect),
    );
    let builder = UiBuilder::new()
        .accessibility_role(Role::Toolbar)
        .accessibility_label(lang.pick("Image zoom", "Zoom de l'image", "Zoom de la imagen"));
    child.bounded_scope(builder, |ui| {
        frame.show(ui, |ui| {
            ui.set_min_size(vec2(
                (pill_rect.width() - 2.0 * SPACE_8).max(0.0),
                ROW_HEIGHT,
            ));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_4;
                if toolbar_icon_btn(
                    ui,
                    ToolbarGlyph::Minus,
                    lang.pick("Zoom out", "Zoom arrière", "Alejar"),
                    true,
                )
                .clicked()
                {
                    action = Some(PillAction::ZoomOut);
                }
                zoom_readout(ui, magnification);
                if toolbar_icon_btn(
                    ui,
                    ToolbarGlyph::Icon(icons::PLUS),
                    lang.pick("Zoom in", "Zoom avant", "Acercar"),
                    true,
                )
                .clicked()
                {
                    action = Some(PillAction::ZoomIn);
                }
                let (sep, _) = ui.allocate_exact_size(vec2(HAIRLINE, 16.0), Sense::hover());
                ui.painter().vline(
                    sep.center().x,
                    sep.y_range(),
                    Stroke::new(HAIRLINE, palette.border),
                );
                let button = Button::new(mode_label)
                    .variant(Variant::Ghost)
                    .size(Size::Sm)
                    .width(mode_width)
                    .enabled(mode_enabled)
                    .show(ui);
                if button.clicked() {
                    if at_fit {
                        action = Some(PillAction::ActualSize);
                    } else if magnification > 0.0 && fit_mag.is_finite() && fit_mag > 0.0 {
                        action = Some(PillAction::Fit(fit_mag / magnification));
                    }
                }
            });
        });
    });
    action
}

/// Paint a subtle repeating checkerboard behind images that can contain alpha.
fn paint_checkerboard(ui: &Ui, rect: Rect, dark: bool) {
    let key = Id::unique(("noura-checkerboard", dark));
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<TextureHandle>(key))
        .unwrap_or_else(|| {
            let (light_sq, dark_sq) = if dark {
                (
                    Color32::from_rgb(0x2a, 0x2a, 0x32),
                    Color32::from_rgb(0x1e, 0x1e, 0x24),
                )
            } else {
                (
                    Color32::from_rgb(0xff, 0xff, 0xff),
                    Color32::from_rgb(0xeb, 0xeb, 0xf0),
                )
            };
            let pixels = [light_sq, dark_sq, dark_sq, light_sq];
            let image = ColorImage::new([2, 2], pixels.to_vec());
            let options = TextureOptions {
                magnification: egui::TextureFilter::Nearest,
                minification: egui::TextureFilter::Nearest,
                wrap_mode: egui::TextureWrapMode::Repeat,
                ..Default::default()
            };
            let handle =
                ui.ctx()
                    .load_texture(format!("noura-checkerboard-{dark}"), image, options);
            ui.ctx()
                .data_mut(|data| data.insert_temp(key, handle.clone()));
            handle
        });
    let uv = Rect::from_min_max(
        pos2(0.0, 0.0),
        pos2(rect.width() / CHECKER_TILE, rect.height() / CHECKER_TILE),
    );
    ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
}

/// What the image's menu asks for besides a copy of the image.
enum MenuChoice {
    CopyPath,
    Reveal,
}

/// Put the image at `address` on the clipboard at its own size, once its
/// pixels are decoded. `copying` stays set while they aren't yet.
fn copy(ui: &Ui, app: &mut App, tab: TabId, address: &str, copying: &mut bool) {
    match ui.ctx().try_load_image(address, SizeHint::default()) {
        Ok(egui::load::ImagePoll::Ready { image }) => {
            let rgba = image
                .pixels
                .iter()
                .flat_map(|pixel| pixel.to_srgba_unmultiplied())
                .collect();
            app.copy_image(
                tab,
                &ClipboardImage {
                    size: image.size,
                    rgba,
                },
            );
            *copying = false;
        }
        Ok(egui::load::ImagePoll::Pending { .. }) => ui.ctx().request_repaint(),
        // No decoder reads it, and the tab says so.
        Err(_) => *copying = false,
    }
}

/// What the tab says when no decoder can draw the image.
fn cant_show(lang: app_core::i18n::Lang) -> &'static str {
    lang.pick(
        "Can\u{2019}t open this image. Check that the file is a supported format.",
        "Impossible d\u{2019}ouvrir cette image. Vérifiez que son format est pris en charge.",
        "No se puede abrir esta imagen. Comprueba que el formato sea compatible.",
    )
}

/// Show the loading spinner only after the shared waiting delay.
fn delayed_waiting(ui: &mut Ui, waiting_since: &mut Option<Instant>, palette: &Palette) {
    let lang = crate::common::lang(ui.ctx());
    let since = *waiting_since.get_or_insert_with(Instant::now);
    let waited = since.elapsed();
    // kit-ok: image viewer canvas background
    Frame::new().fill(palette.muted).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        if waited < crate::pdf_view::SHOW_WAITING_AFTER {
            ui.ctx()
                .request_repaint_after(crate::pdf_view::SHOW_WAITING_AFTER.saturating_sub(waited));
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() / 3.0);
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
                response.widget_info(|| {
                    WidgetInfo::labeled(
                        Role::ProgressIndicator,
                        true,
                        lang.pick("Opening image", "Ouverture de l'image", "Abriendo imagen"),
                    )
                });
                paint_spinner(ui, rect, palette.muted_foreground);
                ui.add_space(SPACE_8);
                muted(
                    ui,
                    lang.pick(
                        "Opening image\u{2026}",
                        "Ouverture de l'image\u{2026}",
                        "Abriendo imagen\u{2026}",
                    ),
                );
            });
        }
    });
}

fn failed(ui: &mut Ui, palette: &Palette, message: &str) {
    // kit-ok: image viewer canvas background
    Frame::new().fill(palette.muted).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.scope(|ui| {
                ui.set_max_width(ERROR_MAX_WIDTH);
                Alert::destructive(message).show(ui);
            });
        });
    });
}
