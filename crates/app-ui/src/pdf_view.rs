//! The PDF tab: a toolbar that goes through the pages, zooms them and
//! searches the PDF, the thumbnails
//! panel or the outline panel, the pages one under the other in a scroll area with the search's
//! matches marked on them, and the password
//! form of a locked PDF. `app-core` reads, lays out, draws and searches the
//! PDF on the PDF's own thread; this view uploads the tiles it draws, puts
//! each where its pixels meet the screen's, and tells it how wide the tab
//! is, at which interface zoom, and which part of the pages shows. A pinch
//! over the pages, or Command and the scroll wheel, zooms them at the
//! pointer. A click on a link follows it.

use std::{collections::HashMap, time::Instant};

use app_core::{
    App, PAGE_GAP, PdfArea, PdfHighlight, PdfLinkTarget, PdfPageStep, PdfPicture, PdfState,
    PdfTileKey, PdfView, THUMBNAIL_MAX_HEIGHT, THUMBNAIL_WIDTH, TabId,
};
use egui::{
    Align, Align2, Color32, ColorImage, CornerRadius, CursorIcon, Event, EventFilter, Frame, Id,
    Key, Layout, Modifiers, Panel, PointerButton, Popup, Pos2, Rect, RichText, ScrollArea, Sense,
    Shadow, Stroke, StrokeKind, TextEdit, TextureHandle, TextureOptions, Ui, UiBuilder, Vec2,
    WidgetInfo, accesskit::Role, accesskit::Toggled, emath::GuiRounding, load::SizedTexture, pos2,
    text_edit::TextEditState, text_selection::CCursorRange, vec2,
};
use zeroize::Zeroize;

use crate::{
    common::{
        Btn, NodeBounds, Size, Variant, focus_ring, muted, paint_spinner, primary_button,
        status_callout,
    },
    icons::{self, Icon},
    selection::scroll_near_edges,
    theme::{
        BODY_SIZE, HAIRLINE, ICON, ICON_SMALL, Palette, ROW_HEIGHT, SIDEBAR_SIZE, SPACE_0, SPACE_4,
        SPACE_8, SPACE_12, SPACE_16, SPACE_24, SUPPORTING_SIZE, TITLE_SIZE, Weight, card_frame,
        control_radius, control_sm_radius, font, margin_xy, spacing, surface_shadow,
    },
};

/// How wide the thumbnails panel is, in points.
const THUMBNAILS_WIDTH: f32 = THUMBNAIL_WIDTH + 32.0;

/// Fixed width for the zoom percentage readout so nearby controls stay put.
const ZOOM_LABEL_WIDTH: f32 = 48.0;

/// Width of the PDF search field, including its leading icon and clear button.
const SEARCH_WIDTH: f32 = 176.0;

/// Width of the locked-PDF password card.
const LOCKED_CARD_WIDTH: f32 = 320.0;

/// How far an arrow key scrolls the pages, in points.
const LINE_SCROLL: f32 = 40.0;

/// How long a PDF opens or unlocks before its tab says so.
pub const SHOW_WAITING_AFTER: std::time::Duration = std::time::Duration::from_millis(300);

/// How much of the view Page Up, Page Down and Space scroll.
const PAGE_SCROLL: f32 = 0.9;

/// What each PDF tab keeps on this side: its fields and the pictures it
/// uploaded.
#[derive(Default)]
pub(crate) struct PdfViews {
    tabs: HashMap<TabId, PdfTab>,
}

/// The most characters the password field takes: a PDF password counts
/// at most 127 bytes, and the PDF ignores any past them.
const PASSWORD_CHARS: usize = 127;

/// The room the password field's text has before it moves, which would
/// leave a copy behind: four bytes for each character it takes.
const PASSWORD_ROOM: usize = PASSWORD_CHARS * 4;

#[derive(Default)]
struct PdfTab {
    /// What the search field holds.
    search: String,
    /// Mod-F asked for the search field, which takes the keyboard and
    /// selects what it holds when it next draws.
    find: bool,
    /// What the page field holds: the page at the top of the view, or
    /// what you type while it has the keyboard.
    page_field: String,
    /// ⌥⌘G asked for the page field, as Mod-F does for the search field.
    go_to_page: bool,
    /// What the password field holds, until you unlock. It's wiped when
    /// the tab closes.
    password: String,
    /// The password field took the keyboard since the form showed.
    password_focused: bool,
    /// The tiles as uploaded, each with its picture's generation.
    tiles: HashMap<PdfTileKey, Option<(u64, TextureHandle)>>,
    thumbnails: HashMap<usize, Option<(u64, TextureHandle)>>,
    /// The page, and the newest jump the pages had made, when the
    /// thumbnails panel last brought the page's thumbnail into view. `None`
    /// while the panel is hidden.
    thumbnails_followed: Option<(usize, u64)>,
    /// How far the thumbnails panel was scrolled, and how tall the part
    /// that showed was, last frame.
    thumbnails_offset: f32,
    thumbnails_height: f32,
    /// The newest jump the pages made.
    jumped: u64,
    /// Where the pages were scrolled to, and the size of the part that
    /// showed, last frame.
    offset: Vec2,
    shown: Vec2,
}

impl Drop for PdfTab {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}

impl PdfViews {
    /// Forget the tabs that closed, with their pictures.
    pub(crate) fn retain(&mut self, app: &App) {
        self.tabs.retain(|tab, _| {
            app.tabs().iter().any(|open| open.id() == *tab)
                || app.side_tabs().iter().any(|open| open.id() == *tab)
        });
    }
}

/// What you did in the tab this frame, for after it draws.
enum Action {
    ToggleThumbnails,
    ToggleOutline,
    /// Show or hide the entries under this entry of the outline.
    ToggleOutlineItem(usize),
    /// Go where this entry of the outline leads.
    FollowOutline(usize),
    GoTo(usize),
    Step(PdfPageStep),
    ZoomIn,
    ZoomOut,
    FitWidth,
    Search(String),
    NextMatch,
    PreviousMatch,
    Unlock,
    Retry,
    /// The part of the pages that showed.
    Shown(PdfArea),
    /// A pinch zoomed the pages by this factor, at this place in the view.
    Pinch(f32, [f32; 2]),
    Thumbnail(usize, f32),
    /// A press on the pages at this place in them, with Shift or without.
    Press([f32; 2], bool),
    /// A drag from the press to this place in the pages.
    Drag([f32; 2]),
    SelectAll,
    ClearSelection,
    Copy,
    /// The press ended without a drag.
    Click,
    /// A screen reader followed the link at this index of this page.
    FollowLink(usize, usize),
}

/// Draw the PDF tab `tab`. Returns `false` when the tab shows no PDF.
pub(crate) fn show(
    ui: &mut Ui,
    app: &mut App,
    views: &mut PdfViews,
    window: Id,
    tab: TabId,
) -> bool {
    let lang = app.lang();
    let Some(pdf) = app.pdf(tab) else {
        return false;
    };
    let view = views.tabs.entry(tab).or_default();
    let mut actions = Vec::new();
    if !matches!(pdf.state(), PdfState::Locked { .. }) {
        view.password_focused = false;
    }
    match pdf.state() {
        PdfState::Opening | PdfState::Unlocking => {
            // Most PDFs open within a frame or two: the tab stays blank
            // until then, and says it's opening only past a moment.
            let palette = Palette::of(ui.ctx());
            let waited = pdf.waiting_for().unwrap_or_default();
            Frame::new().fill(palette.muted).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                if waited < SHOW_WAITING_AFTER {
                    ui.ctx()
                        .request_repaint_after(SHOW_WAITING_AFTER.saturating_sub(waited));
                } else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() / 3.0);
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
                        response.widget_info(|| {
                            WidgetInfo::labeled(
                                Role::ProgressIndicator,
                                true,
                                lang.pick("Opening PDF", "Ouverture du PDF", "Abriendo PDF"),
                            )
                        });
                        paint_spinner(ui, rect, palette.muted_foreground);
                        ui.add_space(SPACE_8);
                        muted(
                            ui,
                            lang.pick(
                                "Opening PDF\u{2026}",
                                "Ouverture du PDF\u{2026}",
                                "Abriendo PDF\u{2026}",
                            ),
                        );
                    });
                }
            });
        }
        PdfState::Locked { wrong } => password_form(ui, view, window, tab, *wrong, &mut actions),
        PdfState::Failed { message } => {
            let message = crate::common::message(ui.ctx(), message).into_owned();
            let palette = Palette::of(ui.ctx());
            Frame::new().fill(palette.muted).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() / 3.0);
                    ui.scope(|ui| {
                        ui.set_max_width(LOCKED_CARD_WIDTH);
                        status_callout(ui.ctx(), true).show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&message)
                                        .size(BODY_SIZE)
                                        .color(palette.destructive),
                                )
                                .wrap(),
                            );
                        });
                    });
                    ui.add_space(SPACE_12);
                    if Btn::new(lang.pick("Try again", "Réessayer", "Reintentar"))
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                    {
                        actions.push(Action::Retry);
                    }
                });
            });
        }
        PdfState::Ready => {
            if find_key(ui, search_id(window, tab)) {
                view.find = true;
            }
            if go_to_page_key(ui, page_field_id(window, tab)) {
                view.go_to_page = true;
            }
            let fields = [page_field_id(window, tab), search_id(window, tab)];
            toolbar(ui, pdf, view, fields, &mut actions);
            if pdf.thumbnails_shown() {
                thumbnails(ui, pdf, view, tab, &mut actions);
            } else {
                view.thumbnails_followed = None;
            }
            if pdf.outline_shown() {
                outline(ui, pdf, tab, &mut actions);
            }
            // The pages lay out for the width that's left, before they
            // draw.
            let palette = Palette::of(ui.ctx());
            Frame::new().fill(palette.muted).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                let width = (ui.available_width() - 2.0 * PAGE_GAP).max(1.0);
                app.size_pdf(
                    tab,
                    width,
                    ui.ctx().pixels_per_point(),
                    ui.ctx().zoom_factor(),
                );
                if let Some(pdf) = app.pdf(tab) {
                    pages(ui, pdf, view, tab, &mut actions);
                }
            });
        }
    }
    for action in actions {
        apply(ui, app, view, window, tab, action);
    }
    true
}

fn apply(ui: &Ui, app: &mut App, view: &mut PdfTab, window: Id, tab: TabId, action: Action) {
    match action {
        Action::ToggleThumbnails => app.pdf_toggle_thumbnails(tab),
        Action::ToggleOutline => app.pdf_toggle_outline(tab),
        Action::ToggleOutlineItem(index) => app.pdf_toggle_outline_item(tab, index),
        Action::FollowOutline(index) => app.pdf_follow_outline(tab, index),
        Action::GoTo(page) => app.pdf_go_to(tab, page),
        Action::Step(step) => app.pdf_step(tab, step),
        Action::ZoomIn => app.pdf_zoom_in(tab),
        Action::ZoomOut => app.pdf_zoom_out(tab),
        Action::FitWidth => app.pdf_fit_width(tab),
        Action::Search(query) => app.search_pdf(tab, &query),
        Action::NextMatch => app.pdf_next_match(tab),
        Action::PreviousMatch => app.pdf_previous_match(tab),
        Action::Unlock => {
            let password = std::mem::take(&mut view.password);
            // The form takes the keyboard again if the password is wrong,
            // however soon it comes back.
            view.password_focused = false;
            // The field's undo history holds what you typed too.
            ui.ctx()
                .data_mut(|data| data.remove::<TextEditState>(password_id(window, tab)));
            app.pdf_unlock(tab, password);
        }
        Action::Retry => app.retry_pdf(tab),
        Action::Shown(area) => app.show_pdf_area(tab, area),
        Action::Pinch(factor, at) => app.pdf_zoom_by(tab, factor, at),
        Action::Thumbnail(page, pixels_per_point) => {
            app.want_pdf_thumbnail(tab, page, pixels_per_point);
        }
        Action::Press(at, extend) => app.pdf_press(tab, at, extend, Instant::now()),
        Action::Drag(at) => app.pdf_drag(tab, at),
        Action::SelectAll => app.pdf_select_all(tab),
        Action::ClearSelection => app.pdf_clear_selection(tab),
        Action::Copy => app.copy_pdf_selection(tab),
        Action::Click => app.pdf_click(tab),
        Action::FollowLink(page, index) => app.pdf_follow_link(tab, page, index),
    }
}

fn password_id(window: Id, tab: TabId) -> Id {
    window.with(("pdf-password", tab))
}

fn search_id(window: Id, tab: TabId) -> Id {
    window.with(("pdf-search", tab))
}

fn page_field_id(window: Id, tab: TabId) -> Id {
    window.with(("pdf-page-field", tab))
}

/// Whether ⌥⌘G, or Ctrl-Alt-G, was pressed for the page field `field`,
/// which takes it unless another text field has the keyboard.
fn go_to_page_key(ui: &Ui, field: Id) -> bool {
    let ctx = ui.ctx();
    let elsewhere = ctx.text_edit_focused() && !ctx.memory(|memory| memory.has_focus(field));
    !elsewhere
        && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND | Modifiers::ALT, Key::G))
}

/// Whether Mod-F was pressed for the search field `field`, which takes
/// it unless another text field has the keyboard, as in a note.
fn find_key(ui: &Ui, field: Id) -> bool {
    let ctx = ui.ctx();
    let elsewhere = ctx.text_edit_focused() && !ctx.memory(|memory| memory.has_focus(field));
    !elsewhere && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F))
}

/// Ask for the password of a locked PDF. Enter or Unlock tries it. The
/// field takes the keyboard when the form shows, and again after a wrong
/// password.
fn password_form(
    ui: &mut Ui,
    view: &mut PdfTab,
    window: Id,
    tab: TabId,
    wrong: bool,
    actions: &mut Vec<Action>,
) {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    Frame::new().fill(palette.muted).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() / 4.0).max(SPACE_24));
            let card = card_frame(ui.ctx());
            let inner_width = LOCKED_CARD_WIDTH - 2.0 * SPACE_16;
            ui.allocate_ui_with_layout(
                vec2(LOCKED_CARD_WIDTH, 0.0),
                Layout::top_down(Align::Center),
                |ui| {
                    card.show(ui, |ui| {
                        ui.set_width(inner_width);
                        ui.vertical_centered(|ui| {
                            ui.spacing_mut().item_spacing.y = SPACE_8;
                            let (tile, _) =
                                ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                            ui.painter().rect(
                                tile,
                                control_radius(),
                                palette.muted,
                                Stroke::new(HAIRLINE, palette.border),
                                StrokeKind::Inside,
                            );
                            let icon_rect =
                                Rect::from_center_size(tile.center(), Vec2::splat(ICON));
                            paint_lock(ui.painter(), icon_rect, palette.foreground);
                            ui.add_space(SPACE_4);
                            ui.label(
                                RichText::new(lang.pick(
                                    "This PDF is locked",
                                    "Ce PDF est verrouillé",
                                    "Este PDF está bloqueado",
                                ))
                                .font(font(
                                    ui.ctx(),
                                    TITLE_SIZE,
                                    Weight::Semibold,
                                )),
                            );
                            if wrong {
                                let builder = UiBuilder::new().accessibility_role(Role::Alert);
                                ui.bounded_scope(builder, |ui| {
                                    status_callout(ui.ctx(), true).show(ui, |ui| {
                                        ui.set_width(inner_width - 2.0 * SPACE_12);
                                        ui.centered_and_justified(|ui| {
                                            ui.label(
                                                RichText::new(lang.pick(
                                                    "Wrong password",
                                                    "Mot de passe incorrect",
                                                    "Contraseña incorrecta",
                                                ))
                                                .size(SUPPORTING_SIZE)
                                                .color(palette.destructive),
                                            );
                                        });
                                    });
                                });
                            }
                            ui.add_space(SPACE_4);
                            make_room(&mut view.password);
                            let field = ui
                                .add(
                                    TextEdit::singleline(&mut view.password)
                                        .id(password_id(window, tab))
                                        .password(true)
                                        .char_limit(PASSWORD_CHARS)
                                        .hint_text(lang.pick(
                                            "Password",
                                            "Mot de passe",
                                            "Contraseña",
                                        ))
                                        .desired_width(inner_width),
                                )
                                .accessible_name(lang.pick(
                                    "PDF password",
                                    "Mot de passe du PDF",
                                    "Contraseña del PDF",
                                ));
                            if !view.password_focused {
                                field.request_focus();
                                view.password_focused = true;
                            }
                            let entered = field.lost_focus()
                                && ui.input(|input| input.key_pressed(Key::Enter));
                            ui.add_space(SPACE_4);
                            let unlock = primary_button(
                                ui,
                                lang.pick("Unlock", "Déverrouiller", "Desbloquear"),
                                !view.password.is_empty(),
                            )
                            .clicked();
                            if (entered || unlock) && !view.password.is_empty() {
                                actions.push(Action::Unlock);
                            }
                        });
                    });
                },
            );
        });
    });
}

/// Give the password field's text [`PASSWORD_ROOM`] bytes, so typing
/// never moves it. An undo in the field hands it text with no room to
/// spare, so the text moves to a new string and Noura wipes the old one.
fn make_room(password: &mut String) {
    if password.capacity() >= PASSWORD_ROOM {
        return;
    }
    let mut roomy = String::with_capacity(PASSWORD_ROOM);
    roomy.push_str(password);
    std::mem::replace(password, roomy).zeroize();
}

/// Paint a horizontal minus stroke matching the regular icon weight and width
/// inside `rect`.
pub(crate) fn paint_minus(painter: &egui::Painter, rect: Rect, color: Color32) {
    let ppp = painter.pixels_per_point();
    let side = rect.width().min(rect.height());
    let half = (side * (88.0 / 256.0)).max(4.0);
    let thickness = (side * (16.0 / 256.0)).max(1.0);
    let center_y = rect.center().y.round_to_pixels(ppp);
    let bar = Rect::from_min_max(
        pos2(
            (rect.center().x - half).round_to_pixels(ppp),
            center_y - thickness * 0.5,
        ),
        pos2(
            (rect.center().x + half).round_to_pixels(ppp),
            center_y + thickness * 0.5,
        ),
    );
    painter.rect_filled(
        bar,
        CornerRadius::same((thickness * 0.5).ceil() as u8),
        color,
    );
}

/// Paint a padlock outline matching the regular icon weight inside `rect`.
pub(crate) fn paint_lock(painter: &egui::Painter, rect: Rect, color: Color32) {
    let side = rect.width().min(rect.height());
    let scale = side / 256.0;
    let origin = rect.center() - Vec2::splat(side * 0.5);
    let pt = |x: f32, y: f32| origin + vec2(x, y) * scale;
    let stroke = Stroke::new((16.0 * scale).max(1.2), color);
    let body = Rect::from_min_max(pt(40.0, 96.0), pt(216.0, 224.0));
    painter.rect_stroke(
        body,
        CornerRadius::same((16.0 * scale).round().max(2.0) as u8),
        stroke,
        StrokeKind::Middle,
    );
    let mut shackle = Vec::with_capacity(17);
    shackle.push(pt(88.0, 96.0));
    shackle.push(pt(88.0, 56.0));
    let arc_center = pt(128.0, 56.0);
    let arc_radius = 40.0 * scale;
    for step in 1..12 {
        let angle = std::f32::consts::PI + std::f32::consts::PI * (step as f32 / 12.0);
        shackle.push(pos2(
            arc_center.x + arc_radius * angle.cos(),
            arc_center.y + arc_radius * angle.sin(),
        ));
    }
    shackle.push(pt(168.0, 56.0));
    shackle.push(pt(168.0, 96.0));
    painter.add(egui::Shape::line(shackle, stroke));
    painter.circle_filled(pt(128.0, 160.0), (14.0 * scale).max(1.5), color);
}

/// What glyph a square toolbar icon button draws.
pub(crate) enum ToolbarGlyph {
    Icon(Icon),
    Minus,
}

/// A square ghost toolbar button using [`Btn`] with `muted_foreground`
/// dimmed when disabled.
pub(crate) fn toolbar_icon_btn(
    ui: &mut Ui,
    glyph: ToolbarGlyph,
    label: &str,
    enabled: bool,
) -> egui::Response {
    if enabled && let ToolbarGlyph::Icon(icon) = glyph {
        return Btn::icon_only(icon, label)
            .variant(Variant::Ghost)
            .size(Size::Sm)
            .show(ui)
            .on_hover_text(label);
    }
    let palette = Palette::of(ui.ctx());
    let response = Btn::new("")
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .width(ROW_HEIGHT)
        .enabled(enabled)
        .show(ui)
        .accessible_name(label)
        .on_hover_text(label);
    let color = if enabled {
        palette.foreground
    } else {
        palette.muted_foreground.gamma_multiply(0.45)
    };
    let square = Rect::from_center_size(response.rect.center(), Vec2::splat(ICON_SMALL));
    match glyph {
        ToolbarGlyph::Icon(icon) => icons::paint(ui.painter(), icon, square, color, false),
        ToolbarGlyph::Minus => paint_minus(ui.painter(), square, color),
    }
    response
}

/// A sidebar-styled toggle button for the Thumbnails and Outline panels.
fn toggle_btn(ui: &mut Ui, active: bool, label: &str) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let mut button = Btn::new(label).variant(Variant::Ghost).size(Size::Sm);
    if active {
        button = button.fill(palette.sidebar_accent);
    }
    let response = button.show(ui);
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_toggled(if active {
            Toggled::True
        } else {
            Toggled::False
        });
    });
    response
}

/// Paint a fixed-width zoom percentage label exposed to screen readers.
pub(crate) fn zoom_readout(ui: &mut Ui, magnification: f32) -> egui::Response {
    let palette = Palette::of(ui.ctx());
    let text = format!("{:.0}%", magnification * 100.0);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ZOOM_LABEL_WIDTH, ROW_HEIGHT), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        &text,
        font(ui.ctx(), SIDEBAR_SIZE, Weight::Medium),
        palette.foreground,
    );
    response
}

/// Go through the pages, zoom them and search the PDF. `fields` are the
/// page field's id and the search field's.
fn toolbar(
    ui: &mut Ui,
    pdf: &PdfView,
    view: &mut PdfTab,
    [page_field, field]: [Id; 2],
    actions: &mut Vec<Action>,
) {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let roles = spacing(ui.ctx());
    let builder = UiBuilder::new()
        .accessibility_role(Role::Toolbar)
        .accessibility_label(lang.pick(
            "PDF navigation",
            "Navigation du PDF",
            "Navegación del PDF",
        ));
    let frame = Frame::new()
        .fill(palette.sidebar)
        .inner_margin(margin_xy(SPACE_12, SPACE_4))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            // Each group wraps to the next row whole when the tab is narrow.
            ui.bounded_scope(builder, |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_12;
                ui.spacing_mut().item_spacing.y = SPACE_4;
                ui.horizontal_wrapped(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = roles.gap_tight;
                        if toggle_btn(
                            ui,
                            pdf.thumbnails_shown(),
                            lang.pick("Thumbnails", "Vignettes", "Miniaturas"),
                        )
                        .clicked()
                        {
                            actions.push(Action::ToggleThumbnails);
                        }
                        if !pdf.outline().is_empty()
                            && toggle_btn(
                                ui,
                                pdf.outline_shown(),
                                lang.pick("Outline", "Sommaire", "Índice"),
                            )
                            .clicked()
                        {
                            actions.push(Action::ToggleOutline);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = roles.gap_tight;
                        page_controls(ui, pdf, view, page_field, actions);
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = roles.gap_tight;
                        if toolbar_icon_btn(
                            ui,
                            ToolbarGlyph::Minus,
                            lang.pick("Zoom out", "Zoom arrière", "Alejar"),
                            true,
                        )
                        .clicked()
                        {
                            actions.push(Action::ZoomOut);
                        }
                        zoom_readout(ui, pdf.magnification());
                        if toolbar_icon_btn(
                            ui,
                            ToolbarGlyph::Icon(icons::PLUS),
                            lang.pick("Zoom in", "Zoom avant", "Acercar"),
                            true,
                        )
                        .clicked()
                        {
                            actions.push(Action::ZoomIn);
                        }
                        ui.add_space(roles.gap_tight);
                        if Btn::new(lang.pick(
                            "Fit width",
                            "Ajuster à la largeur",
                            "Ajustar al ancho",
                        ))
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .show(ui)
                        .clicked()
                        {
                            actions.push(Action::FitWidth);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = roles.gap_tight;
                        search(ui, pdf, view, field, actions);
                    });
                });
            });
        });
    let rect = frame.response.rect;
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - HAIRLINE * 0.5,
        Stroke::new(HAIRLINE, palette.sidebar_border),
    );
}

/// Previous page, the page field `field` and how many pages there are,
/// and Next page. The field shows the page at the top of the view, and
/// Enter goes to the page you typed. ⌥⌘G gives it the keyboard and
/// selects its number.
fn page_controls(
    ui: &mut Ui,
    pdf: &PdfView,
    view: &mut PdfTab,
    field: Id,
    actions: &mut Vec<Action>,
) {
    let lang = crate::common::lang(ui.ctx());
    let page = pdf.page_at_top();
    let count = pdf.page_count();
    if toolbar_icon_btn(
        ui,
        ToolbarGlyph::Icon(icons::CARET_LEFT),
        lang.pick("Previous page", "Page précédente", "Página anterior"),
        page > 1,
    )
    .clicked()
    {
        actions.push(Action::Step(PdfPageStep::Previous));
    }
    if !ui.memory(|memory| memory.has_focus(field)) {
        view.page_field = page.to_string();
    }
    let response = ui
        .add(
            TextEdit::singleline(&mut view.page_field)
                .id(field)
                .char_limit(9)
                .align(Align2::CENTER_CENTER)
                .desired_width(40.0),
        )
        .accessible_name(lang.pick("Page number", "Numéro de page", "Número de página"));
    if std::mem::take(&mut view.go_to_page) {
        response.request_focus();
        let mut state = TextEditState::load(ui.ctx(), field).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::select_all_str(&view.page_field)));
        state.store(ui.ctx(), field);
    }
    if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
        // A number past the end goes to the last page; anything else stays.
        if let Ok(asked) = view.page_field.trim().parse::<usize>()
            && asked > 0
        {
            actions.push(Action::GoTo(asked));
        }
    }
    ui.add_space(spacing(ui.ctx()).gap_tight);
    muted(
        ui,
        &app_core::format_in!(lang, "of {count}", "sur {count}", "de {count}"),
    );
    if toolbar_icon_btn(
        ui,
        ToolbarGlyph::Icon(icons::CARET_RIGHT),
        lang.pick("Next page", "Page suivante", "Página siguiente"),
        page < count,
    )
    .clicked()
    {
        actions.push(Action::Step(PdfPageStep::Next));
    }
}

/// The search field `field`, the buttons that move between matches and
/// how many there are. Enter goes to the next match, Shift-Enter to the
/// one before. Mod-F gives the field the keyboard and selects its text.
fn search(ui: &mut Ui, pdf: &PdfView, view: &mut PdfTab, field: Id, actions: &mut Vec<Action>) {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let roles = spacing(ui.ctx());
    let search = pdf.search();
    let focused = ui.memory(|memory| memory.has_focus(field));
    let has_query = !view.search.is_empty();
    let stroke = if focused {
        Stroke::new(HAIRLINE, palette.brand)
    } else {
        Stroke::new(HAIRLINE, palette.input)
    };
    let shadow = if focused {
        Shadow {
            offset: [0, 0],
            blur: 0,
            spread: 3,
            color: palette.brand.gamma_multiply(0.3),
        }
    } else {
        Shadow::NONE
    };
    let mut cleared = false;
    let right_margin = if has_query { SPACE_0 } else { SPACE_8 };
    let response = Frame::new()
        .fill(palette.control)
        .stroke(stroke)
        .corner_radius(control_radius())
        .inner_margin(egui::Margin {
            left: SPACE_8 as i8,
            right: right_margin as i8,
            top: SPACE_0 as i8,
            bottom: SPACE_0 as i8,
        })
        .shadow(shadow)
        .show(ui, |ui| {
            let inner_width = SEARCH_WIDTH - SPACE_8 - right_margin;
            ui.set_width(inner_width);
            ui.set_height(ROW_HEIGHT);
            ui.spacing_mut().interact_size.y = ROW_HEIGHT;
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = SPACE_4;
                let (icon_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(ICON_SMALL), Sense::hover());
                icons::paint(
                    ui.painter(),
                    icons::SEARCH,
                    icon_rect,
                    palette.muted_foreground,
                    false,
                );
                let clear_room = if has_query {
                    ROW_HEIGHT + SPACE_4
                } else {
                    SPACE_0
                };
                let text_width = (inner_width - ICON_SMALL - SPACE_4 - clear_room).max(24.0);
                let response = ui
                    .add(
                        TextEdit::singleline(&mut view.search)
                            .id(field)
                            .frame(Frame::NONE)
                            .align(Align2::LEFT_CENTER)
                            .hint_text(lang.pick(
                                "Find in PDF",
                                "Rechercher dans le PDF",
                                "Buscar en el PDF",
                            ))
                            .desired_width(text_width),
                    )
                    .accessible_name(lang.pick(
                        "Find in PDF",
                        "Rechercher dans le PDF",
                        "Buscar en el PDF",
                    ));
                if has_query
                    && Btn::icon_only(
                        icons::CLOSE,
                        lang.pick("Clear search", "Effacer la recherche", "Borrar búsqueda"),
                    )
                    .variant(Variant::Ghost)
                    .size(Size::Sm)
                    .show(ui)
                    .on_hover_text(lang.pick(
                        "Clear search",
                        "Effacer la recherche",
                        "Borrar búsqueda",
                    ))
                    .clicked()
                {
                    cleared = true;
                }
                response
            })
            .inner
        })
        .inner;
    if cleared {
        view.search.clear();
        actions.push(Action::Search(String::new()));
        response.request_focus();
    }
    if std::mem::take(&mut view.find) {
        response.request_focus();
        let mut state = TextEditState::load(ui.ctx(), field).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::select_all_str(&view.search)));
        state.store(ui.ctx(), field);
    }
    let query = view.search.trim();
    let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    if !cleared && (response.changed() || (entered && query != search.query)) {
        actions.push(Action::Search(query.to_owned()));
    } else if entered {
        if ui.input(|input| input.modifiers.shift) {
            actions.push(Action::PreviousMatch);
        } else {
            actions.push(Action::NextMatch);
        }
    }
    if entered {
        // The field keeps the keyboard, so Enter moves on again.
        response.request_focus();
    }
    let any = !search.matches.is_empty();
    if toolbar_icon_btn(
        ui,
        ToolbarGlyph::Icon(icons::CARET_LEFT),
        lang.pick("Previous match", "Résultat précédent", "Resultado anterior"),
        any,
    )
    .clicked()
    {
        actions.push(Action::PreviousMatch);
    }
    if toolbar_icon_btn(
        ui,
        ToolbarGlyph::Icon(icons::CARET_RIGHT),
        lang.pick("Next match", "Résultat suivant", "Resultado siguiente"),
        any,
    )
    .clicked()
    {
        actions.push(Action::NextMatch);
    }
    let status = if search.searching {
        lang.pick("Searching\u{2026}", "Recherche\u{2026}", "Buscando\u{2026}")
            .to_owned()
    } else if search.query.is_empty() {
        String::new()
    } else if let Some(current) = search.current {
        app_core::format_in!(
            lang,
            "{} of {}",
            "{} sur {}",
            "{} de {}",
            current + 1,
            search.matches.len()
        )
    } else {
        lang.pick("No matches", "Aucun résultat", "Sin resultados")
            .to_owned()
    };
    if !status.is_empty() {
        ui.add_space(roles.gap_tight);
        let builder = UiBuilder::new().accessibility_role(Role::Status);
        ui.bounded_scope(builder, |ui| muted(ui, &status));
    }
}

/// `picture` as an image egui can upload, unless it has no pixels on a
/// side, which no texture can hold, or its bytes don't fill it.
pub(crate) fn picture_image(picture: &PdfPicture) -> Option<ColorImage> {
    let size = [picture.width as usize, picture.height as usize];
    let filled = size[0] > 0 && size[1] > 0 && picture.rgba.len() == size[0] * size[1] * 4;
    filled.then(|| ColorImage::from_rgba_premultiplied(size, &picture.rgba))
}

/// Upload `picture` unless `uploaded` holds it already, and return the
/// texture that shows it. `None` when the picture can't be uploaded.
fn upload(
    ui: &Ui,
    uploaded: &mut Option<(u64, TextureHandle)>,
    picture: &PdfPicture,
    name: &str,
) -> Option<TextureHandle> {
    if let Some((generation, texture)) = uploaded
        && *generation == picture.generation
    {
        return Some(texture.clone());
    }
    let texture = ui
        .ctx()
        .load_texture(name, picture_image(picture)?, TextureOptions::LINEAR);
    *uploaded = Some((picture.generation, texture.clone()));
    Some(texture)
}

/// `size` scaled to fit within `bounds`, keeping its shape, but at least a
/// point on each side so a sliver of a page still shows.
fn fit_within(size: [f32; 2], bounds: Vec2) -> Vec2 {
    let [width, height] = size.map(|side| side.max(f32::EPSILON));
    let scale = (bounds.x / width).min(bounds.y / height);
    vec2((width * scale).max(1.0), (height * scale).max(1.0))
}

/// The offset that brings the rows from `top` to `bottom` into a view
/// `height` tall scrolled to `offset`, scrolling as little as it can:
/// `None` when they show already. Rows taller than the view show from
/// their top.
fn into_view(offset: f32, height: f32, top: f32, bottom: f32) -> Option<f32> {
    let wanted = if top < offset || bottom - top >= height {
        top
    } else if bottom > offset + height {
        bottom - height
    } else {
        offset
    };
    (wanted != offset).then_some(wanted)
}

/// One thumbnail per page, in a panel beside the pages. Picking one
/// scrolls to its page. When the page that shows changes, or the pages
/// jump, the panel scrolls to bring its thumbnail into view; between
/// those, you scroll the panel where you like.
fn thumbnails(
    ui: &mut Ui,
    pdf: &PdfView,
    view: &mut PdfTab,
    tab: TabId,
    actions: &mut Vec<Action>,
) {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let pixels_per_point = ui.ctx().pixels_per_point();
    let size_of = |page: usize| pdf.page_size(page).unwrap_or([612.0, 792.0]);
    // Rows share one height so the panel scrolls without measuring every
    // page: the first page's, which most PDFs keep, within a half and
    // twice the thumbnail's width. Each page fits its row's box at its own
    // shape.
    let [first_width, first_height] = size_of(1);
    let box_height = (THUMBNAIL_WIDTH * first_height / first_width.max(1.0))
        .clamp(THUMBNAIL_WIDTH / 2.0, THUMBNAIL_MAX_HEIGHT);
    let bounds = vec2(THUMBNAIL_WIDTH, box_height);
    let row = box_height + 24.0;
    // The panel forgets the thumbnails `app-core` no longer keeps.
    view.thumbnails
        .retain(|page, _| pdf.thumbnail(*page).is_some());
    Panel::left(("pdf-thumbnails", tab))
        .resizable(false)
        .exact_size(THUMBNAILS_WIDTH)
        .frame(
            Frame::new()
                .fill(palette.sidebar)
                .inner_margin(margin_xy(SPACE_4, SPACE_4)),
        )
        .show(ui, |ui| {
            ui.set_panel_bounds();
            let panel_border_x = ui.max_rect().right() + SPACE_4 - HAIRLINE * 0.5;
            let panel_y = ui.clip_rect().y_range();
            let builder = UiBuilder::new()
                .accessibility_role(Role::List)
                .accessibility_label(lang.pick(
                    "Page thumbnails",
                    "Vignettes des pages",
                    "Miniaturas de páginas",
                ));
            ui.bounded_scope(builder, |ui| {
                let mut area = ScrollArea::vertical()
                    .id_salt(("pdf-thumbnails", tab))
                    .auto_shrink(false);
                let follow = (pdf.page(), view.jumped);
                if view.thumbnails_followed != Some(follow) {
                    view.thumbnails_followed = Some(follow);
                    let top =
                        pdf.page().saturating_sub(1) as f32 * (row + ui.spacing().item_spacing.y);
                    // The panel's height, before it first showed.
                    let height = if view.thumbnails_height > 0.0 {
                        view.thumbnails_height
                    } else {
                        ui.available_height()
                    };
                    if let Some(offset) = into_view(view.thumbnails_offset, height, top, top + row)
                    {
                        area = area.vertical_scroll_offset(offset);
                    }
                }
                let output = area.show_rows(ui, row, pdf.page_count(), |ui, rows| {
                    for page in rows.start + 1..=rows.end {
                        actions.push(Action::Thumbnail(page, pixels_per_point));
                        let size = fit_within(size_of(page), bounds);
                        let current = page == pdf.page();
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), row), Sense::click());
                        let response = response.accessible_name(app_core::format_in!(
                            lang,
                            "Page {page}",
                            "Page {page}",
                            "Página {page}"
                        ));
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_role(Role::Button);
                            node.set_selected(current);
                        });
                        let frame = Rect::from_center_size(
                            rect.center_top() + vec2(0.0, SPACE_4 + box_height / 2.0),
                            size,
                        );
                        let corner = control_sm_radius();
                        let painter = ui.painter();
                        painter.add(surface_shadow(dark).as_shape(frame, corner));
                        painter.rect_filled(frame, corner, Color32::WHITE);
                        let slot = view.thumbnails.entry(page).or_default();
                        if let Some(texture) = pdf
                            .thumbnail(page)
                            .and_then(|picture| upload(ui, slot, picture, "pdf-thumbnail"))
                        {
                            egui::Image::from_texture(SizedTexture::new(texture.id(), size))
                                .corner_radius(corner)
                                .paint_at(ui, frame);
                        }
                        let stroke = if current {
                            Stroke::new(2.0, palette.ring)
                        } else if response.hovered() {
                            Stroke::new(1.5, palette.foreground.gamma_multiply(0.35))
                        } else {
                            Stroke::new(HAIRLINE, palette.border)
                        };
                        painter.rect_stroke(frame, corner, stroke, StrokeKind::Outside);
                        if response.has_focus() {
                            focus_ring(painter, frame, corner, &palette);
                        }
                        let label_color = if current {
                            palette.foreground
                        } else {
                            palette.muted_foreground
                        };
                        let label_weight = if current {
                            Weight::Semibold
                        } else {
                            Weight::Regular
                        };
                        painter.text(
                            pos2(rect.center().x, rect.top() + box_height + SPACE_8),
                            Align2::CENTER_TOP,
                            page.to_string(),
                            font(ui.ctx(), SUPPORTING_SIZE, label_weight),
                            label_color,
                        );
                        if response.clicked() {
                            actions.push(Action::GoTo(page));
                        }
                    }
                });
                view.thumbnails_offset = output.state.clamped_offset().y;
                view.thumbnails_height = output.inner_rect.height();
            });
            ui.painter().vline(
                panel_border_x,
                panel_y,
                Stroke::new(HAIRLINE, palette.sidebar_border),
            );
        });
}

/// How wide the outline panel is, in points, and how tall each entry,
/// and how far each level of entries sits in from the one above it.
const OUTLINE_WIDTH: f32 = 240.0;
const OUTLINE_ROW: f32 = ROW_HEIGHT;
const OUTLINE_INDENT: f32 = 14.0;

/// The outline in a panel beside the pages, each entry under the one it
/// belongs to. The caret before an entry with entries under it shows
/// or hides them, and a click elsewhere on an entry goes where it leads.
fn outline(ui: &mut Ui, pdf: &PdfView, tab: TabId, actions: &mut Vec<Action>) {
    let lang = crate::common::lang(ui.ctx());
    let palette = Palette::of(ui.ctx());
    let items = pdf.outline();
    let rows = pdf.outline_rows();
    Panel::left(("pdf-outline", tab))
        .resizable(false)
        .exact_size(OUTLINE_WIDTH)
        .frame(
            Frame::new()
                .fill(palette.sidebar)
                .inner_margin(margin_xy(SPACE_4, SPACE_4)),
        )
        .show(ui, |ui| {
            ui.set_panel_bounds();
            let panel_border_x = ui.max_rect().right() + SPACE_4 - HAIRLINE * 0.5;
            let panel_y = ui.clip_rect().y_range();
            let builder = UiBuilder::new()
                .accessibility_role(Role::Tree)
                .accessibility_label(lang.pick("Outline", "Sommaire", "Índice"));
            ui.bounded_scope(builder, |ui| {
                ScrollArea::vertical()
                    .id_salt(("pdf-outline", tab))
                    .auto_shrink(false)
                    .show_rows(ui, OUTLINE_ROW, rows.len(), |ui, shown| {
                        for row in &rows[shown] {
                            let Some(item) = items.get(row.index) else {
                                continue;
                            };
                            outline_row(ui, item, *row, actions);
                        }
                    });
            });
            ui.painter().vline(
                panel_border_x,
                panel_y,
                Stroke::new(HAIRLINE, palette.sidebar_border),
            );
        });
}

/// One entry of the outline, `item`, which shows as `row`.
fn outline_row(
    ui: &mut Ui,
    item: &app_core::PdfOutlineItem,
    row: app_core::PdfOutlineRow,
    actions: &mut Vec<Action>,
) {
    let lang = crate::common::lang(ui.ctx());
    use egui::accesskit::Action as Access;
    let palette = Palette::of(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), OUTLINE_ROW), Sense::click());
    let title = if item.title.is_empty() {
        item.target.as_ref().map_or_else(
            || lang.pick("Untitled", "Sans titre", "Sin título").to_owned(),
            |target| link_label(target, lang),
        )
    } else {
        item.title.clone()
    };
    response.widget_info(|| WidgetInfo::labeled(Role::TreeItem, true, &title));
    let id = response.id;
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_level(item.depth + 1);
        if let Some(expanded) = row.expanded {
            node.set_expanded(expanded);
            node.add_action(if expanded {
                Access::Collapse
            } else {
                Access::Expand
            });
        }
    });
    let indent = item.depth.min(12) as f32 * OUTLINE_INDENT + SPACE_4;
    let toggle = Rect::from_min_size(
        rect.min + vec2(indent, SPACE_0),
        vec2(OUTLINE_INDENT, rect.height()),
    );
    let toggled = row.expanded.is_some()
        && (ui.input(|input| {
            input.has_accesskit_action_request(id, Access::Expand)
                || input.has_accesskit_action_request(id, Access::Collapse)
        }) || (response.clicked()
            && response
                .interact_pointer_pos()
                .is_some_and(|pos| toggle.contains(pos))));
    if toggled {
        actions.push(Action::ToggleOutlineItem(row.index));
    } else if response.clicked() {
        actions.push(Action::FollowOutline(row.index));
    }
    let corner = control_sm_radius();
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, corner, palette.sidebar_accent);
    }
    if response.has_focus() {
        focus_ring(painter, rect, corner, &palette);
    }
    let color = palette.foreground;
    if let Some(expanded) = row.expanded {
        let icon = if expanded {
            icons::CARET_DOWN
        } else {
            icons::CARET_RIGHT
        };
        let icon_color = if response.hovered() {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        let icon_rect = Rect::from_center_size(toggle.center(), Vec2::splat(ICON_SMALL));
        icons::paint(painter, icon, icon_rect, icon_color, false);
    }
    let left = toggle.right() + SPACE_4;
    let galley = egui::WidgetText::from(RichText::new(title).font(font(
        ui.ctx(),
        SIDEBAR_SIZE,
        Weight::Regular,
    )))
    .into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (rect.right() - left - SPACE_4).max(1.0),
        egui::TextStyle::Body,
    );
    let top = rect.center().y - galley.size().y / 2.0;
    ui.painter().galley(pos2(left, top), galley, color);
}

/// How the keyboard scrolls the pages.
#[derive(Debug, Clone, Copy, PartialEq)]
enum KeyScroll {
    By(f32),
    Top,
    Bottom,
}

/// How the keys pressed this frame scroll the pages, while the pages
/// `pages` or nothing has the keyboard: a line with the arrows, most of
/// the view with Page Up, Page Down and Space, to either end with Home and
/// End. Takes the keys it uses.
fn key_scroll(ui: &Ui, pages: Id, shown: f32) -> Option<KeyScroll> {
    if ui.memory(|memory| memory.focused().is_some_and(|focused| focused != pages)) {
        return None;
    }
    let page = shown * PAGE_SCROLL;
    ui.input_mut(|input| {
        let mut scroll = None;
        // Shift-Space first, which Space alone would take.
        for (modifiers, key, by) in [
            (Modifiers::SHIFT, Key::Space, KeyScroll::By(-page)),
            (Modifiers::NONE, Key::Space, KeyScroll::By(page)),
            (Modifiers::NONE, Key::PageDown, KeyScroll::By(page)),
            (Modifiers::NONE, Key::PageUp, KeyScroll::By(-page)),
            (Modifiers::NONE, Key::ArrowDown, KeyScroll::By(LINE_SCROLL)),
            (Modifiers::NONE, Key::ArrowUp, KeyScroll::By(-LINE_SCROLL)),
            (Modifiers::NONE, Key::Home, KeyScroll::Top),
            (Modifiers::NONE, Key::End, KeyScroll::Bottom),
        ] {
            if input.consume_key(modifiers, key) {
                scroll = Some(by);
            }
        }
        scroll
    })
}

/// ⌥↓ goes to the next page and ⌥↑ to the previous one, as in Preview,
/// while the pages `pages` or nothing has the keyboard. Takes the keys it
/// uses.
fn page_keys(ui: &Ui, pages: Id, actions: &mut Vec<Action>) {
    if ui.memory(|memory| memory.focused().is_some_and(|focused| focused != pages)) {
        return;
    }
    ui.input_mut(|input| {
        if input.consume_key(Modifiers::ALT, Key::ArrowDown) {
            actions.push(Action::Step(PdfPageStep::Next));
        }
        if input.consume_key(Modifiers::ALT, Key::ArrowUp) {
            actions.push(Action::Step(PdfPageStep::Previous));
        }
    });
}

/// What the keys pressed this frame do to the selected text, while the
/// pages `pages` or nothing has the keyboard: Mod-A selects every page's
/// text, and with text selected, Mod-C or the Edit menu's Copy copies it
/// and Escape selects nothing. Takes the keys and events it uses.
fn selection_keys(ui: &Ui, pages: Id, selected: bool, actions: &mut Vec<Action>) {
    if ui.memory(|memory| memory.focused().is_some_and(|focused| focused != pages)) {
        return;
    }
    ui.input_mut(|input| {
        if input.consume_key(Modifiers::COMMAND, Key::A) {
            actions.push(Action::SelectAll);
        }
        if !selected {
            return;
        }
        let copy_event = input
            .events
            .iter()
            .any(|event| matches!(event, Event::Copy));
        input.events.retain(|event| !matches!(event, Event::Copy));
        if input.consume_key(Modifiers::COMMAND, Key::C) || copy_event {
            actions.push(Action::Copy);
        }
        if input.consume_key(Modifiers::NONE, Key::Escape) {
            actions.push(Action::ClearSelection);
        }
    });
}

/// The pages one under the other in a scroll area, as `app-core` lays
/// them out. Only the pages that show draw. Each page draws its tiles at
/// one of their pixels to each of the screen's, over tiles drawn for an
/// older zoom or for a blurred preview until the new ones arrive. A page
/// with none yet shows white, or says it couldn't be drawn.
fn pages(ui: &mut Ui, pdf: &PdfView, view: &mut PdfTab, tab: TabId, actions: &mut Vec<Action>) {
    let lang = crate::common::lang(ui.ctx());
    let pixels_per_point = ui.ctx().pixels_per_point();
    let [width, height] = pdf.content_size();
    // A click on the pages gives them the keyboard, arrows included.
    let pages_id = ui.make_persistent_id(("pdf-pages-surface", tab));
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            pages_id,
            EventFilter {
                vertical_arrows: true,
                ..EventFilter::default()
            },
        );
    });
    // Before the arrows scroll, which would take ⌥↓ and ⌥↑ too.
    page_keys(ui, pages_id, actions);
    selection_keys(ui, pages_id, pdf.has_selection(), actions);
    let jump = pdf.jump().filter(|jump| jump.seq != view.jumped);
    let mut offset = view.offset;
    if let Some(jump) = jump {
        offset.y = jump.top;
        if let Some(left) = jump.left {
            offset.x = left;
        }
    } else if let Some(scroll) = key_scroll(ui, pages_id, view.shown.y) {
        offset.y = match scroll {
            KeyScroll::By(by) => offset.y + by,
            KeyScroll::Top => 0.0,
            KeyScroll::Bottom => height,
        };
    }
    let mut area = ScrollArea::both()
        .id_salt(("pdf-pages", tab))
        .auto_shrink(false)
        .content_margin(0.0);
    if offset != view.offset {
        // No further than the pages reach, which would bounce back.
        let reach = (vec2(width, height) - view.shown).max(Vec2::ZERO);
        area = area.scroll_offset(offset.clamp(Vec2::ZERO, reach));
    }
    let output = area.show_viewport(ui, |ui, viewport| {
        ui.set_min_size(vec2(width, height));
        let surface = ui.interact(ui.clip_rect(), pages_id, Sense::click_and_drag());
        surface.widget_info(|| {
            let mut info = WidgetInfo::new(Role::ScrollView);
            info.label = Some(lang.pick("Pages", "Pages", "Páginas").to_owned());
            info
        });
        if surface.clicked() {
            surface.request_focus();
        }
        let origin = ui.max_rect().min;
        select(ui, pdf, &surface, origin, actions);
        for page in pdf.pages_between(viewport.min.y, viewport.max.y) {
            draw_page(ui, pdf, view, origin, page, pixels_per_point, actions);
        }
    });
    if let Some(jump) = jump {
        view.jumped = jump.seq;
    }
    view.offset = output.state.clamped_offset();
    view.shown = output.inner_rect.size();
    // Textures go with the tiles `app-core` forgot.
    view.tiles.retain(|key, _| pdf.tile(key).is_some());
    actions.push(Action::Shown(PdfArea {
        left: view.offset.x,
        top: view.offset.y,
        width: view.shown.x,
        height: view.shown.y,
        jump: view.jumped,
    }));
    // A pinch over the pages zooms them at the pointer, after `app-core`
    // learned what shows.
    let zoom = ui.input(|input| input.zoom_delta());
    if zoom != 1.0
        && ui.rect_contains_pointer(output.inner_rect)
        && let Some(pointer) = ui.input(|input| input.pointer.hover_pos())
    {
        let at = pointer - output.inner_rect.min;
        actions.push(Action::Pinch(zoom, [at.x, at.y]));
    }
    // The tiles at the new size are asked for once the pinch settles.
    if let Some(after) = pdf.settles_in() {
        ui.ctx().request_repaint_after(after);
    }
}

/// Select text and follow links with the pointer on the pages `surface`,
/// whose layout starts at `origin`: a press starts a selection, or extends
/// it with Shift, a drag moves its end and scrolls the pages near the
/// view's top and bottom, a click follows the link under it, and the right
/// button offers Copy while text is selected. The pointer shows a hand
/// over a link, with a web link's address beside it, and an I-beam over
/// other text.
fn select(
    ui: &Ui,
    pdf: &PdfView,
    surface: &egui::Response,
    origin: Pos2,
    actions: &mut Vec<Action>,
) {
    let lang = crate::common::lang(ui.ctx());
    let place = |pos: Pos2| {
        let at = pos - origin;
        [at.x, at.y]
    };
    // A press and its release can come in one frame, as a quick click's,
    // which leaves the pointer no press origin.
    let (pressed, shift, pointer) = ui.input(|input| {
        let pressed = input.events.iter().find_map(|event| match event {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => Some(*pos),
            _ => None,
        });
        (pressed, input.modifiers.shift, input.pointer.latest_pos())
    });
    if let Some(pos) = pressed
        && (surface.hovered() || surface.is_pointer_button_down_on())
    {
        surface.request_focus();
        actions.push(Action::Press(place(pos), shift));
    }
    let dragging = surface.dragged_by(PointerButton::Primary);
    if dragging && let Some(pos) = pointer {
        actions.push(Action::Drag(place(pos)));
        scroll_near_edges(ui, ui.clip_rect(), pos);
    }
    if surface.clicked() {
        actions.push(Action::Click);
    }
    let link = surface
        .hover_pos()
        .and_then(|pos| pdf.link_at(place(pos)))
        .filter(|_| !dragging);
    let over_text = surface
        .hover_pos()
        .is_some_and(|pos| pdf.over_text(place(pos)));
    if link.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    } else if dragging || over_text {
        ui.ctx().set_cursor_icon(CursorIcon::Text);
    }
    if pdf.has_selection() {
        Popup::context_menu(surface)
            .style(crate::theme::menu_style)
            .show(|ui| {
                if ui.button(lang.pick("Copy", "Copier", "Copiar")).clicked() {
                    actions.push(Action::Copy);
                    ui.close();
                }
            });
    }
}

/// Draw the page `page`, whose layout starts at `origin`, on a screen with
/// `pixels_per_point`.
fn draw_page(
    ui: &mut Ui,
    pdf: &PdfView,
    view: &mut PdfTab,
    origin: Pos2,
    page: usize,
    pixels_per_point: f32,
    actions: &mut Vec<Action>,
) {
    let lang = crate::common::lang(ui.ctx());
    let Some([left, top, width, height]) = pdf.page_rect(page) else {
        return;
    };
    // The page's corner sits on a pixel, so each of its tiles' pixels
    // falls on one of the screen's.
    let corner = (origin + vec2(left, top)).round_to_pixels(pixels_per_point);
    let rect = Rect::from_min_size(corner, vec2(width, height));
    let clip = ui.clip_rect();
    let painter = ui.painter().clone();
    let dark = ui.visuals().dark_mode;
    painter.add(surface_shadow(dark).as_shape(rect, CornerRadius::ZERO));
    painter.rect_filled(rect, 0.0, Color32::WHITE);
    let density = pdf.density();
    let mut drawn = false;
    for newest in [false, true] {
        for tile in pdf
            .tiles(page)
            .filter(|tile| (tile.key.density() == density) == newest)
        {
            drawn = true;
            let points = if newest {
                1.0 / pixels_per_point
            } else {
                pdf.scale() / tile.key.density()
            };
            let place = Rect::from_min_size(
                corner + vec2(tile.x as f32, tile.y as f32) * points,
                vec2(tile.picture.width as f32, tile.picture.height as f32) * points,
            );
            if !clip.intersects(place) {
                continue;
            }
            let slot = view.tiles.entry(tile.key).or_default();
            if let Some(texture) = upload(ui, slot, &tile.picture, "pdf-tile") {
                painter.image(
                    texture.id(),
                    place,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
    }
    let palette = Palette::of(ui.ctx());
    // The search's matches, over the page's pixels, where the page lays
    // them out at its zoom.
    let marks: Vec<(PdfHighlight, Rect)> = pdf
        .highlights(page)
        .into_iter()
        .map(|mark| {
            let [left, top, width, height] = mark.rect;
            let place = Rect::from_min_size(corner + vec2(left, top), vec2(width, height));
            (mark, place)
        })
        .filter(|(_, place)| clip.intersects(*place))
        .collect();
    for (mark, place) in &marks {
        let fill = if mark.current {
            palette.current_search_match
        } else {
            palette.search_match
        };
        painter.rect_filled(*place, 1.0, fill);
    }
    // The selected text, over the page's pixels like the matches.
    let selection = ui.visuals().selection.bg_fill;
    let selected: Vec<Rect> = pdf
        .selection_rects(page)
        .into_iter()
        .map(|[left, top, width, height]| {
            Rect::from_min_size(corner + vec2(left, top), vec2(width, height))
        })
        .collect();
    for place in &selected {
        if clip.intersects(*place) {
            painter.rect_filled(*place, 0.0, selection);
        }
    }
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, palette.border),
        StrokeKind::Outside,
    );
    let count = pdf.page_count();
    let response = ui.interact(rect, ui.scope_id().with(("pdf-page", page)), Sense::hover());
    for (part, (mark, place)) in marks.iter().enumerate() {
        let id = ui.scope_id().with(("pdf-match", page, part));
        let response = ui.interact(*place, id, Sense::hover());
        response.widget_info(|| {
            let mut info = WidgetInfo::new(Role::Mark);
            info.label = Some(lang.pick("Match", "Résultat", "Resultado").to_owned());
            info
        });
        let current = mark.current;
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_selected(current));
    }
    // The page's links, for screen readers, which can follow them.
    let scale = pdf.scale();
    for (index, link) in pdf.links(page).iter().enumerate() {
        let [left, top, width, height] = link.rect.map(|side| side * scale);
        let place = Rect::from_min_size(corner + vec2(left, top), vec2(width, height));
        if !clip.intersects(place) {
            continue;
        }
        let id = ui.scope_id().with(("pdf-link", page, index));
        let response = ui.interact(place, id, Sense::hover());
        let label = link_label(&link.target, lang);
        response.widget_info(|| WidgetInfo::labeled(Role::Link, true, &label));
        // A web link shows its address, except while you select text.
        if let PdfLinkTarget::Web(address) = &link.target
            && ui.ctx().dragged_id().is_none()
        {
            response.on_hover_text_at_pointer(address.as_str());
        }
        ui.ctx()
            .accesskit_node_builder(id, |node| node.add_action(egui::accesskit::Action::Click));
        if ui.input(|input| input.has_accesskit_action_request(id, egui::accesskit::Action::Click))
        {
            actions.push(Action::FollowLink(page, index));
        }
    }
    // The selected text on the page, for screen readers.
    if let (Some(around), Some(text)) = (
        selected.iter().copied().reduce(Rect::union),
        pdf.selected_text_on(page),
    ) {
        let id = ui.scope_id().with(("pdf-selection", page));
        let response = ui.interact(around.intersect(rect), id, Sense::hover());
        response.widget_info(|| {
            let mut info = WidgetInfo::new(Role::Mark);
            info.label = Some(lang.pick("Selection", "Sélection", "Selección").to_owned());
            info
        });
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_value(text));
    }
    if drawn || !pdf.page_failed(page) {
        response.widget_info(|| {
            let mut info = WidgetInfo::new(Role::Image);
            info.label = Some(app_core::format_in!(
                lang,
                "Page {page} of {count}",
                "Page {page} sur {count}",
                "Página {page} de {count}"
            ));
            info
        });
        // Until its first pixels come, the page shows white, which takes a
        // moment, and reads as busy.
        if !drawn {
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_busy());
        }
        return;
    }
    let shows = rect.intersect(clip);
    if shows.height() < 40.0 || shows.width() < 40.0 {
        return;
    }
    let builder = UiBuilder::new()
        .max_rect(shows)
        .layout(Layout::top_down(Align::Center))
        .accessibility_role(Role::Status);
    ui.bounded_scope(builder, |ui| {
        ui.add_space((shows.height() / 3.0).min(120.0));
        let text = app_core::format_in!(
            lang,
            "Couldn\u{2019}t load page {page}. Reopen the file to try again.",
            "Impossible de charger la page {page}. Rouvrez le fichier pour réessayer.",
            "No se pudo cargar la página {page}. Vuelve a abrir el archivo para reintentar."
        );
        ui.label(RichText::new(text).color(Palette::light().muted_foreground));
    });
}

/// What a screen reader reads for a link that leads to `target`.
fn link_label(target: &PdfLinkTarget, lang: app_core::i18n::Lang) -> String {
    match target {
        PdfLinkTarget::Web(address) => address.clone(),
        PdfLinkTarget::Page(destination) => {
            app_core::format_in!(lang, "Page {}", "Page {}", "Página {}", destination.page)
        }
        PdfLinkTarget::Step(PdfPageStep::First) => lang
            .pick("First page", "Première page", "Primera página")
            .to_owned(),
        PdfLinkTarget::Step(PdfPageStep::Previous) => lang
            .pick("Previous page", "Page précédente", "Página anterior")
            .to_owned(),
        PdfLinkTarget::Step(PdfPageStep::Next) => lang
            .pick("Next page", "Page suivante", "Página siguiente")
            .to_owned(),
        PdfLinkTarget::Step(PdfPageStep::Last) => lang
            .pick("Last page", "Dernière page", "Última página")
            .to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use app_core::PdfPicture;
    use egui::vec2;

    use super::{PASSWORD_CHARS, PASSWORD_ROOM, fit_within, into_view, make_room, picture_image};

    #[test]
    fn a_row_comes_into_view_with_the_least_scroll() {
        // A view 500 points tall, scrolled 1,000 down.
        assert_eq!(into_view(1000.0, 500.0, 1100.0, 1250.0), None);
        assert_eq!(into_view(1000.0, 500.0, 900.0, 1050.0), Some(900.0));
        assert_eq!(into_view(1000.0, 500.0, 1400.0, 1550.0), Some(1050.0));
        assert_eq!(into_view(1000.0, 500.0, 60_000.0, 60_150.0), Some(59_650.0));
        // A row taller than the view shows from its top.
        assert_eq!(into_view(1000.0, 100.0, 1050.0, 1200.0), Some(1050.0));
        assert_eq!(into_view(1050.0, 100.0, 1050.0, 1200.0), None);
    }

    fn picture(width: u32, height: u32, bytes: usize) -> PdfPicture {
        PdfPicture {
            page: 1,
            width,
            height,
            rgba: Arc::from(vec![255; bytes]),
            generation: 0,
        }
    }

    #[test]
    fn a_picture_with_no_pixels_on_a_side_is_never_uploaded() {
        assert!(picture_image(&picture(0, 1, 0)).is_none());
        assert!(picture_image(&picture(4096, 0, 0)).is_none());
        assert!(picture_image(&picture(2, 2, 12)).is_none(), "too few bytes");
        let image = picture_image(&picture(2, 1, 8)).unwrap();
        assert_eq!(image.size, [2, 1]);
    }

    #[test]
    fn a_thumbnail_keeps_its_pages_shape_inside_its_row() {
        let bounds = vec2(100.0, 129.0);
        // A page as tall as the row's first is as wide as the panel.
        let letter = fit_within([612.0, 792.0], vec2(100.0, 100.0 * 792.0 / 612.0));
        assert!((letter.x - 100.0).abs() < 0.01 && (letter.y - 129.41).abs() < 0.01);
        // A taller page fits the row's height and narrows to its shape.
        let tall = fit_within([612.0, 1584.0], bounds);
        assert!((tall.y - 129.0).abs() < 0.01);
        assert!((tall.x / tall.y - 612.0 / 1584.0).abs() < 0.001);
        // A wider page fits the panel's width.
        let wide = fit_within([1584.0, 612.0], bounds);
        assert!((wide.x - 100.0).abs() < 0.01);
        assert!((wide.x / wide.y - 1584.0 / 612.0).abs() < 0.001);
        // A sliver still shows a point.
        assert_eq!(fit_within([14400.0, 1.0], bounds).y, 1.0);
        assert_eq!(fit_within([1.0, 14400.0], bounds).x, 1.0);
    }

    #[test]
    fn the_password_moves_to_a_roomy_string_and_keeps_its_text() {
        // As an undo leaves it: no room past the text.
        let mut password = String::from("open sesame");
        password.shrink_to_fit();
        assert!(password.capacity() < PASSWORD_ROOM);

        make_room(&mut password);

        assert_eq!(password, "open sesame");
        assert!(password.capacity() >= PASSWORD_ROOM);
        // Typing up to the limit then fits where the text is.
        let before = password.as_ptr();
        password.push_str(&"\u{e9}".repeat(PASSWORD_CHARS - "open sesame".len()));
        make_room(&mut password);
        assert_eq!(password.as_ptr(), before);
    }
}
