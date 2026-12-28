//! The Files home page: uniform page header, Waiting for you, Needs
//! attention, and a time-grouped gallery of recent workspace files.
//! `app-core` builds what it shows; this draws it and follows the actions
//! you choose.

use std::collections::{HashMap, HashSet};

use app_core::{
    App, FileKind, FileLink, GalleryPreview, Inbox, OpenAs, PluginColor, RecentGroup, RecentNote,
};
use egui::{
    Align, Color32, ColorImage, CornerRadius, Image, Label, Layout, Painter, Rect, Response,
    RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, UiBuilder,
    accesskit::Role,
    load::{SizeHint, SizedTexture, TexturePoll},
    pos2,
    text::{LayoutJob, TextFormat, TextWrapping},
    vec2,
};

use crate::{
    common::{Btn, NodeBounds, Size, Variant, mix},
    icons,
    plugin_view::{self, Pass},
    theme::{
        BODY_SIZE, HAIRLINE, ICON_XS, LARGE_TITLE_SIZE, Palette, SIDEBAR_SIZE, SPACE_0, SPACE_4,
        SPACE_8, SPACE_12, SPACE_16, SPACE_24, SUPPORTING_SIZE, Weight, card_frame, card_radius,
        control_sm_radius, font, margin_xy, plugin_color, surface_shadow, text as themed_text,
    },
};

/// Minimum width of one gallery card before columns wrap.
const CARD_MIN_WIDTH: f32 = 196.0;
/// Fixed height of one gallery card's thumbnail box.
const CARD_THUMB_HEIGHT: f32 = 146.0;
/// Side length of the centered icon tile inside a non-Markdown file card.
const FILE_BADGE_SIDE: f32 = 48.0;
/// Side length of the icon painted inside a non-Markdown file tile.
const FILE_BADGE_ICON: f32 = 24.0;
/// Font size for body preview lines inside a card's thumbnail box.
const PREVIEW_TEXT_SIZE: f32 = 11.0;
/// Height of the uniform page header row (matching Tasks and Calendar).
const HEADER_HEIGHT: f32 = 36.0;
/// Maximum readable measure for Waiting for you and Needs attention blocks.
const MAX_ATTENTION_WIDTH: f32 = 720.0;

/// Uploaded textures and registered image URIs for visible gallery cards.
#[derive(Default)]
pub(crate) struct GalleryTextures {
    entries: HashMap<String, CachedGalleryEntry>,
}

enum CachedGalleryEntry {
    Picture {
        generation: u64,
        texture: TextureHandle,
    },
    ImageUri {
        generation: u64,
        uri: String,
    },
}

impl GalleryTextures {
    fn prune(&mut self, ctx: &egui::Context, keep: &HashSet<&str>) {
        self.entries.retain(|path, entry| {
            let kept = keep.contains(path.as_str());
            if !kept && let CachedGalleryEntry::ImageUri { uri, .. } = entry {
                ctx.forget_image(uri);
            }
            kept
        });
    }

    fn texture_for(
        &mut self,
        ui: &Ui,
        path: &str,
        frame_rect: Rect,
        preview: GalleryPreview,
    ) -> Option<SizedTexture> {
        let ctx = ui.ctx();
        match preview {
            GalleryPreview::Picture {
                width,
                height,
                rgba,
                generation,
            } => {
                if let Some(CachedGalleryEntry::Picture {
                    generation: held,
                    texture,
                }) = self.entries.get(path)
                    && *held == generation
                {
                    return Some(SizedTexture::from_handle(texture));
                }
                if let Some(CachedGalleryEntry::ImageUri { uri, .. }) = self.entries.remove(path) {
                    ctx.forget_image(&uri);
                }
                let expected = (width as usize)
                    .checked_mul(height as usize)?
                    .checked_mul(4)?;
                if rgba.len() != expected || width == 0 || height == 0 {
                    return None;
                }
                let image =
                    ColorImage::from_rgba_premultiplied([width as usize, height as usize], &rgba);
                let texture = ctx.load_texture(
                    format!("noura-gallery-pic-{generation}"),
                    image,
                    TextureOptions::LINEAR,
                );
                let sized = SizedTexture::from_handle(&texture);
                self.entries.insert(
                    path.to_owned(),
                    CachedGalleryEntry::Picture {
                        generation,
                        texture,
                    },
                );
                Some(sized)
            }
            GalleryPreview::ImageBytes {
                bytes,
                extension,
                generation,
            } => {
                let uri = match self.entries.get(path) {
                    Some(CachedGalleryEntry::ImageUri {
                        generation: held,
                        uri,
                    }) if *held == generation => uri.clone(),
                    _ => {
                        if let Some(CachedGalleryEntry::ImageUri { uri, .. }) =
                            self.entries.remove(path)
                        {
                            ctx.forget_image(&uri);
                        }
                        let ext = extension.as_deref().unwrap_or("bin");
                        let uri = format!("bytes://noura-gallery/{generation}.{ext}");
                        ctx.include_bytes(uri.clone(), bytes.to_vec());
                        self.entries.insert(
                            path.to_owned(),
                            CachedGalleryEntry::ImageUri {
                                generation,
                                uri: uri.clone(),
                            },
                        );
                        uri
                    }
                };
                let max_dim =
                    (frame_rect.width().max(frame_rect.height()) * ctx.pixels_per_point() * 2.0)
                        .ceil()
                        .clamp(256.0, 1024.0) as u32;
                match ctx.try_load_texture(
                    &uri,
                    TextureOptions::LINEAR,
                    SizeHint::Size {
                        width: max_dim,
                        height: max_dim,
                        maintain_aspect_ratio: true,
                    },
                ) {
                    Ok(TexturePoll::Ready { texture }) => Some(texture),
                    Ok(TexturePoll::Pending { .. }) | Err(_) => None,
                }
            }
            GalleryPreview::DocumentText { .. }
            | GalleryPreview::Pending
            | GalleryPreview::None => None,
        }
    }
}

/// What you chose on the Files home page.
enum Action {
    NewNote,
    Link(FileLink, OpenAs),
    Note(String, OpenAs),
}

/// The Files home page, built from `pass`.
pub(crate) fn show(ui: &mut Ui, app: &mut App, gallery: &mut GalleryTextures, pass: Pass) {
    crate::image_decoders::install(ui.ctx());
    let inbox = app.inbox(pass.frame);
    let keep: HashSet<&str> = inbox
        .recent_groups
        .iter()
        .flat_map(|group| group.notes.iter().map(|note| note.relative_path.as_str()))
        .collect();
    gallery.prune(ui.ctx(), &keep);
    let action = page(ui, app, gallery, &inbox);
    match action {
        Some(Action::NewNote) => app.new_note(None),
        Some(Action::Link(link, how)) => app.follow_link(&link, how),
        Some(Action::Note(path, how)) => app.open_file(&path, how),
        None => {}
    }
}

fn page(
    ui: &mut Ui,
    app: &mut App,
    gallery: &mut GalleryTextures,
    inbox: &Inbox,
) -> Option<Action> {
    let lang = app.lang();
    let mut action = page_header(ui, lang).then_some(Action::NewNote);
    let mut has_previous = false;
    let attention_width = ui.available_width().min(MAX_ATTENTION_WIDTH);

    if !inbox.waiting.is_empty() {
        ui.add_space(SPACE_8);
        ui.scope(|ui| {
            ui.set_width(attention_width);
            ui.set_max_width(attention_width);
            crate::waiting::list(ui, app, &app_core::WaitingScope::All, &[]);
        });
        has_previous = true;
    }
    if !inbox.needs_attention.is_empty() {
        ui.add_space(if has_previous { SPACE_16 } else { SPACE_8 });
        let link = ui
            .scope(|ui| {
                ui.set_width(attention_width);
                ui.set_max_width(attention_width);
                needs_attention(ui, inbox, lang)
            })
            .inner;
        action = action.or(link);
        has_previous = true;
    }
    if inbox.recent_groups.is_empty() {
        crate::common::empty_state_with(
            ui,
            Some(icons::FILES),
            lang.pick(
                "No notes yet.",
                "Aucune note pour l'instant.",
                "Aún no hay notas.",
            ),
            Some(lang.pick(
                "Create a note to get started.",
                "Créez une note pour commencer.",
                "Crea una nota para empezar.",
            )),
            None::<fn(&mut Ui)>,
        );
        return action;
    }

    let available = ui.available_width().max(1.0);
    let cols = ((available + SPACE_16) / (CARD_MIN_WIDTH + SPACE_16))
        .floor()
        .max(1.0) as usize;
    let card_width =
        ((available - SPACE_16 * (cols.saturating_sub(1) as f32)) / cols as f32).max(1.0);

    for (index, group) in inbox.recent_groups.iter().enumerate() {
        ui.add_space(if has_previous || index > 0 {
            SPACE_16
        } else {
            SPACE_8
        });
        action = action.or(recent_group(ui, app, gallery, group, cols, card_width));
    }
    action
}

/// Uniform top page header matching Tasks and Calendar: left-aligned 22 px
/// semibold "Files" heading vertically centered in a 36 px row, right-aligned
/// "+ New note" primary button, and a full-width hairline divider 12 px below.
fn page_header(ui: &mut Ui, lang: app_core::i18n::Lang) -> bool {
    let files_label = lang.pick("Files", "Fichiers", "Archivos");
    let palette = Palette::of(ui.ctx());
    let mut create = false;
    let builder = UiBuilder::new()
        .accessibility_role(Role::Heading)
        .accessibility_label(files_label);
    ui.bounded_scope(builder, |ui| {
        let title_font = font(ui.ctx(), LARGE_TITLE_SIZE, Weight::Semibold);
        let block_height = ui.fonts_mut(|fonts| fonts.row_height(&title_font));
        let row_height = HEADER_HEIGHT.max(block_height);
        let title = themed_text(ui.ctx(), files_label, LARGE_TITLE_SIZE, Weight::Semibold)
            .color(palette.foreground);
        ui.horizontal(|ui| {
            ui.set_min_height(row_height);
            ui.set_width(ui.available_width());
            let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), row_height));
            let mut end = ui.new_child(
                UiBuilder::new()
                    .max_rect(row)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            create = Btn::new(lang.pick("New note", "Nouvelle note", "Nueva nota"))
                .variant(Variant::Default)
                .size(Size::Sm)
                .icon(icons::PLUS)
                .show(&mut end)
                .clicked();
            let room = (row.width() - end.min_rect().width() - SPACE_16).max(0.0);
            let top_offset = ((row_height - block_height) * 0.5).max(0.0);
            ui.scope(|ui| {
                ui.set_width(room);
                ui.set_max_width(room);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = SPACE_0;
                    ui.add_space(top_offset);
                    ui.add(Label::new(title).truncate());
                });
            });
        });
        let rect = ui.min_rect();
        let y = rect.bottom() + SPACE_12;
        let width = ui.max_rect().x_range().expand(SPACE_24);
        ui.painter()
            .hline(width, y, Stroke::new(HAIRLINE, palette.border));
        let below = y - ui.cursor().top();
        ui.add_space(below.max(0.0));
    });
    create
}

/// A section heading on the Files home page.
fn section_heading(ui: &mut Ui, text: &str, icon: Option<icons::Icon>) {
    plugin_view::section_header_with_icon(ui, text, None, None, icon);
}

/// A bordered box that holds a part's rows.
fn rows<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame(ui.ctx())
        .inner_margin(margin_xy(SPACE_16, SPACE_12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// How a click on a link opens what it names, as a click in the file tree
/// does: a preview, or a kept tab with Cmd-click (Ctrl-click on Windows
/// and Linux) or a middle-click. A double-click can't keep the tab here as
/// it does in the tree: the first click's preview takes the Files page's
/// place, so the second lands on the note.
fn opened_as(ui: &Ui, response: &Response) -> Option<OpenAs> {
    if response.middle_clicked() {
        Some(OpenAs::Kept)
    } else if response.clicked() {
        let command = ui.input(|input| input.modifiers.command);
        Some(if command {
            OpenAs::Kept
        } else {
            OpenAs::Preview
        })
    } else {
        None
    }
}

fn needs_attention(ui: &mut Ui, inbox: &Inbox, lang: app_core::i18n::Lang) -> Option<Action> {
    let heading = lang.pick("Needs attention", "À vérifier", "Requiere atención");
    let palette = Palette::of(ui.ctx());
    let mut action = None;
    section_heading(ui, heading, Some(icons::WARNING));
    ui.add_space(SPACE_4);
    let list = UiBuilder::new()
        .accessibility_role(Role::List)
        .accessibility_label(heading);
    ui.bounded_scope(list, |ui| {
        rows(ui, |ui| {
            for (index, item) in inbox.needs_attention.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                let message = lang.message(&item.message);
                let row = UiBuilder::new()
                    .accessibility_role(Role::ListItem)
                    .accessibility_label(message.as_ref());
                ui.bounded_scope(row, |ui| {
                    ui.add(Label::new(RichText::new(message.as_ref()).size(BODY_SIZE)).wrap());
                    ui.horizontal_wrapped(|ui| {
                        for link in &item.links {
                            let response = attention_link(ui, &lang.action(&link.label), &palette);
                            if let Some(how) = opened_as(ui, &response) {
                                action = Some(Action::Link(link.clone(), how));
                            }
                        }
                    });
                });
            }
        });
    });
    action
}

/// A link inside Needs attention with hover, pointer-down and focus feedback.
fn attention_link(ui: &mut Ui, label: &str, palette: &Palette) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(SUPPORTING_SIZE),
        egui::Color32::PLACEHOLDER,
    );
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Link, true, label));
    if ui.is_rect_visible(rect) {
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        let color = if pressed {
            palette.foreground.gamma_multiply(0.75)
        } else if hovered {
            palette.foreground
        } else {
            palette.muted_foreground
        };
        ui.painter().galley(rect.min, galley, color);
        if hovered || pressed {
            ui.painter()
                .hline(rect.x_range(), rect.bottom(), Stroke::new(HAIRLINE, color));
        }
        if response.has_focus() {
            crate::common::focus_ring(ui.painter(), rect.expand(2.0), control_sm_radius(), palette);
        }
    }
    response
}

fn recent_group(
    ui: &mut Ui,
    app: &App,
    gallery: &mut GalleryTextures,
    group: &RecentGroup,
    cols: usize,
    card_width: f32,
) -> Option<Action> {
    let mut action = None;
    section_heading(ui, &group.label, None);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = SPACE_0;
        ui.add_space(SPACE_4);
        let roles = crate::theme::spacing(ui.ctx());
        let title_font = font(ui.ctx(), SIDEBAR_SIZE, Weight::Semibold);
        let meta_font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
        let (title_h, meta_h) =
            ui.fonts_mut(|fonts| (fonts.row_height(&title_font), fonts.row_height(&meta_font)));
        let folder_line_h = meta_h.max(ICON_XS);
        let two_line_h = CARD_THUMB_HEIGHT + SPACE_8 + title_h + roles.gap_tight + meta_h;
        let three_line_h = two_line_h + roles.gap_tight + folder_line_h;

        for (row_index, row_notes) in group.notes.chunks(cols).enumerate() {
            if row_index > 0 {
                ui.add_space(SPACE_16);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = SPACE_16;
                for note in row_notes {
                    let card_h = if note.shares_title || note.folder.is_some() {
                        three_line_h
                    } else {
                        two_line_h
                    };
                    let picked = ui
                        .push_id(&note.relative_path, |ui| {
                            note_card(ui, app, gallery, note, card_width, card_h)
                        })
                        .inner;
                    if let Some(picked) = picked {
                        action.get_or_insert(picked);
                    }
                }
            });
        }
    });
    action
}

fn note_card(
    ui: &mut Ui,
    app: &App,
    gallery: &mut GalleryTextures,
    note: &RecentNote,
    width: f32,
    height: f32,
) -> Option<Action> {
    let palette = Palette::of(ui.ctx());
    let dark = ui.visuals().dark_mode;
    let roles = crate::theme::spacing(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if response.gained_focus() {
        response.scroll_to_me(None);
    }

    // Notes that share a title show their paths to tell them apart.
    let label = if note.shares_title {
        format!("{}, {}", note.title, note.relative_path)
    } else {
        note.title.clone()
    };
    response.widget_info(|| egui::WidgetInfo::labeled(Role::Link, true, &label));
    let description = note.relative_path.clone();
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_description(description);
    });

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let pressed = response.is_pointer_button_down_on();
        let hovered = response.hovered();
        let corner = card_radius();

        let thumb_rect = Rect::from_min_size(rect.min, vec2(width, CARD_THUMB_HEIGHT));
        let fill = if pressed {
            if dark {
                mix(palette.control_hover, palette.foreground, 0.05)
            } else {
                mix(palette.surface, palette.accent, 0.85)
            }
        } else if hovered {
            if dark {
                mix(palette.surface, palette.control_hover, 0.75)
            } else {
                mix(palette.surface, palette.accent, 0.4)
            }
        } else {
            palette.surface
        };
        let border_color = if hovered || pressed {
            mix(palette.border, palette.foreground, 0.14)
        } else {
            palette.border
        };

        painter.add(surface_shadow(dark).as_shape(thumb_rect, corner));
        painter.rect(
            thumb_rect,
            corner,
            fill,
            Stroke::new(HAIRLINE, border_color),
            StrokeKind::Inside,
        );
        if response.has_focus() {
            crate::common::focus_ring(painter, thumb_rect, corner, &palette);
        }

        // Thumbnail contents inside the card box, clipped cleanly.
        let inner = thumb_rect.shrink(SPACE_12);
        if inner.width() > 0.0 && inner.height() > 0.0 {
            if note.file_kind == FileKind::Markdown {
                let clipped = painter.with_clip_rect(inner);
                paint_markdown_thumbnail(ui, &clipped, inner, note, &palette);
            } else if matches!(
                note.file_kind,
                FileKind::Image | FileKind::Pdf | FileKind::Document | FileKind::Presentation
            ) {
                let preview =
                    app.gallery_preview(&note.relative_path, note.mtime_ns, note.file_kind);
                let frame_rect = thumb_rect.shrink(HAIRLINE);
                let inner_corner = CornerRadius::same(corner.nw.saturating_sub(1));
                match preview {
                    GalleryPreview::DocumentText {
                        ref title,
                        ref excerpt,
                        kind,
                    } => {
                        let clipped = painter.with_clip_rect(inner);
                        paint_document_text_thumbnail(
                            ui,
                            &clipped,
                            inner,
                            note,
                            title.as_deref(),
                            excerpt,
                            kind,
                            fill,
                            &palette,
                            dark,
                        );
                    }
                    other => {
                        if let Some(texture) =
                            gallery.texture_for(ui, &note.relative_path, frame_rect, other)
                        {
                            if note.file_kind == FileKind::Image {
                                paint_cover_image(ui, frame_rect, texture, inner_corner);
                            } else {
                                paint_page_thumbnail(
                                    ui,
                                    frame_rect,
                                    texture,
                                    inner_corner,
                                    &palette,
                                    dark,
                                );
                            }
                        } else {
                            let clipped = painter.with_clip_rect(inner);
                            paint_file_thumbnail(ui, &clipped, inner, note, fill, &palette, dark);
                        }
                    }
                }
            } else {
                let clipped = painter.with_clip_rect(inner);
                paint_file_thumbnail(ui, &clipped, inner, note, fill, &palette, dark);
            }
        }

        // Caption centered directly below the thumbnail box.
        let center_x = rect.center().x;
        let mut y = thumb_rect.bottom() + SPACE_8;

        let caption_title_font = font(ui.ctx(), SIDEBAR_SIZE, Weight::Semibold);
        let mut caption_title_job = LayoutJob::single_section(
            note.title.clone(),
            TextFormat {
                font_id: caption_title_font,
                color: palette.foreground,
                ..Default::default()
            },
        );
        caption_title_job.wrap = TextWrapping {
            max_width: width,
            max_rows: 1,
            break_anywhere: true,
            ..Default::default()
        };
        let caption_title = painter.layout_job(caption_title_job);
        let title_size = caption_title.size();
        painter.galley(
            pos2(center_x - title_size.x * 0.5, y),
            caption_title,
            palette.foreground,
        );
        y += title_size.y + roles.gap_tight;

        let meta_font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular);
        let mut date_job = LayoutJob::single_section(
            note.date_label.clone(),
            TextFormat {
                font_id: meta_font.clone(),
                color: palette.muted_foreground,
                ..Default::default()
            },
        );
        date_job.wrap = TextWrapping {
            max_width: width,
            max_rows: 1,
            break_anywhere: true,
            ..Default::default()
        };
        let date_galley = painter.layout_job(date_job);
        let date_size = date_galley.size();
        painter.galley(
            pos2(center_x - date_size.x * 0.5, y),
            date_galley,
            palette.muted_foreground,
        );
        y += date_size.y + roles.gap_tight;

        let third_text = if note.shares_title {
            Some(note.relative_path.as_str())
        } else {
            note.folder.as_deref()
        };
        if let Some(text) = third_text {
            let show_icon = note.folder.is_some();
            let icon_part = if show_icon { ICON_XS + SPACE_4 } else { 0.0 };
            let text_room = (width - icon_part).max(1.0);
            let mut folder_job = LayoutJob::single_section(
                text.to_owned(),
                TextFormat {
                    font_id: meta_font,
                    color: palette.muted_foreground,
                    ..Default::default()
                },
            );
            folder_job.wrap = TextWrapping {
                max_width: text_room,
                max_rows: 1,
                break_anywhere: true,
                ..Default::default()
            };
            let folder_galley = painter.layout_job(folder_job);
            let folder_size = folder_galley.size();
            let line_h = folder_size.y.max(if show_icon { ICON_XS } else { 0.0 });
            let total_w = icon_part + folder_size.x;
            let start_x = center_x - total_w * 0.5;
            if show_icon {
                let icon_rect = Rect::from_min_size(
                    pos2(start_x, y + (line_h - ICON_XS) * 0.5),
                    vec2(ICON_XS, ICON_XS),
                );
                icons::paint(
                    painter,
                    icons::FOLDER,
                    icon_rect,
                    palette.muted_foreground,
                    false,
                );
            }
            let text_pos = pos2(start_x + icon_part, y + (line_h - folder_size.y) * 0.5);
            let shown = Rect::from_min_size(text_pos, folder_size);
            painter.galley(text_pos, folder_galley, palette.muted_foreground);
            if note.shares_title {
                let path_label = ui.interact(shown, response.id.with("path"), Sense::hover());
                let path_text = note.relative_path.clone();
                path_label.widget_info(|| egui::WidgetInfo::labeled(Role::Label, true, &path_text));
            }
        }
    }

    let response = response.on_hover_text(&note.relative_path);
    opened_as(ui, &response).map(|how| Action::Note(note.relative_path.clone(), how))
}

fn paint_markdown_thumbnail(
    ui: &Ui,
    clipped: &Painter,
    inner: Rect,
    note: &RecentNote,
    palette: &Palette,
) {
    let thumb_title_font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Semibold);
    let mut title_job = LayoutJob::single_section(
        note.title.clone(),
        TextFormat {
            font_id: thumb_title_font,
            color: palette.foreground,
            ..Default::default()
        },
    );
    title_job.wrap = TextWrapping {
        max_width: inner.width(),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let title_galley = clipped.layout_job(title_job);
    let preview_top = inner.top() + title_galley.size().y + SPACE_4;
    clipped.galley(inner.min, title_galley, palette.foreground);

    if !note.preview.is_empty() && preview_top < inner.bottom() {
        let preview_font = font(ui.ctx(), PREVIEW_TEXT_SIZE, Weight::Regular);
        let line_h = ui
            .fonts_mut(|fonts| fonts.row_height(&preview_font))
            .max(1.0);
        let max_rows = ((inner.bottom() - preview_top) / line_h).floor() as usize;
        if max_rows > 0 {
            let mut preview_job = LayoutJob::single_section(
                note.preview.clone(),
                TextFormat {
                    font_id: preview_font,
                    color: palette.muted_foreground,
                    ..Default::default()
                },
            );
            preview_job.wrap = TextWrapping {
                max_width: inner.width(),
                max_rows,
                ..Default::default()
            };
            let preview_galley = clipped.layout_job(preview_job);
            clipped.galley(
                pos2(inner.left(), preview_top),
                preview_galley,
                palette.muted_foreground,
            );
        }
    }
}

fn paint_cover_image(ui: &Ui, rect: Rect, texture: SizedTexture, corner: CornerRadius) {
    let tex_w = texture.size.x.max(1.0);
    let tex_h = texture.size.y.max(1.0);
    let rect_aspect = rect.width() / rect.height().max(1.0);
    let tex_aspect = tex_w / tex_h;
    let uv = if tex_aspect > rect_aspect {
        let keep = rect_aspect / tex_aspect;
        let pad = (1.0 - keep) * 0.5;
        Rect::from_min_max(pos2(pad, 0.0), pos2(1.0 - pad, 1.0))
    } else {
        let keep = tex_aspect / rect_aspect;
        let pad = (1.0 - keep) * 0.5;
        Rect::from_min_max(pos2(0.0, pad), pos2(1.0, 1.0 - pad))
    };
    Image::from_texture(texture)
        .uv(uv)
        .corner_radius(corner)
        .paint_at(ui, rect);
}

fn paint_page_thumbnail(
    ui: &Ui,
    frame_rect: Rect,
    texture: SizedTexture,
    corner: CornerRadius,
    palette: &Palette,
    dark: bool,
) {
    let padded = frame_rect.shrink(SPACE_4);
    if padded.width() <= 0.0 || padded.height() <= 0.0 {
        return;
    }
    let tex_w = texture.size.x.max(1.0);
    let tex_h = texture.size.y.max(1.0);
    let tex_aspect = tex_w / tex_h;
    let box_aspect = padded.width() / padded.height().max(1.0);
    let (draw_rect, uv) = if tex_h > tex_w {
        // Portrait page: fill width aligned to top like Apple Notes so the
        // header and opening content are clearly legible.
        let full_h = padded.width() / tex_aspect;
        let draw_h = full_h.min(padded.height());
        let uv_h = (padded.height() / full_h).min(1.0);
        let draw = Rect::from_min_size(padded.min, vec2(padded.width(), draw_h));
        (draw, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, uv_h)))
    } else {
        // Landscape slide or document: fit whole frame centered with paper mat.
        let (w, h) = if tex_aspect > box_aspect {
            (padded.width(), padded.width() / tex_aspect)
        } else {
            (padded.height() * tex_aspect, padded.height())
        };
        (
            Rect::from_center_size(padded.center(), vec2(w, h)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        )
    };
    let page_corner = CornerRadius::same(corner.nw.saturating_sub(2).max(2));
    ui.painter()
        .rect_filled(draw_rect, page_corner, Color32::WHITE);
    Image::from_texture(texture)
        .uv(uv)
        .corner_radius(page_corner)
        .paint_at(ui, draw_rect);
    let stroke = if dark {
        palette.border.gamma_multiply(0.6)
    } else {
        palette.border
    };
    ui.painter().rect_stroke(
        draw_rect,
        page_corner,
        Stroke::new(HAIRLINE, stroke),
        StrokeKind::Inside,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_document_text_thumbnail(
    ui: &Ui,
    clipped: &Painter,
    inner: Rect,
    note: &RecentNote,
    title: Option<&str>,
    excerpt: &str,
    kind: FileKind,
    surface_fill: Color32,
    palette: &Palette,
    dark: bool,
) {
    let (_, accent) = file_badge_style(kind);
    let accent_color = accent
        .map(|color| plugin_color(ui.ctx(), color))
        .unwrap_or(palette.muted_foreground);
    let bar_h = 3.0;
    clipped.rect_filled(
        Rect::from_min_size(inner.min, vec2(inner.width(), bar_h)),
        CornerRadius::same(2),
        accent_color.gamma_multiply(0.85),
    );
    let heading = title.unwrap_or(&note.title);
    let mut y = inner.top() + bar_h + SPACE_4;
    let title_font = font(ui.ctx(), SUPPORTING_SIZE, Weight::Semibold);
    let mut title_job = LayoutJob::single_section(
        heading.to_owned(),
        TextFormat {
            font_id: title_font,
            color: palette.foreground,
            ..Default::default()
        },
    );
    title_job.wrap = TextWrapping {
        max_width: inner.width(),
        max_rows: 1,
        break_anywhere: true,
        ..Default::default()
    };
    let title_galley = clipped.layout_job(title_job);
    let next_y = y + title_galley.size().y + SPACE_4;
    clipped.galley(pos2(inner.left(), y), title_galley, palette.foreground);
    y = next_y;

    let bottom_limit = inner.bottom() - 18.0;
    if !excerpt.is_empty() && y < bottom_limit {
        let body_font = font(ui.ctx(), PREVIEW_TEXT_SIZE, Weight::Regular);
        let line_h = ui.fonts_mut(|fonts| fonts.row_height(&body_font)).max(1.0);
        let max_rows = ((bottom_limit - y) / line_h).floor() as usize;
        if max_rows > 0 {
            let mut body_job = LayoutJob::single_section(
                excerpt.to_owned(),
                TextFormat {
                    font_id: body_font,
                    color: palette.muted_foreground,
                    ..Default::default()
                },
            );
            body_job.wrap = TextWrapping {
                max_width: inner.width(),
                max_rows,
                ..Default::default()
            };
            let body_galley = clipped.layout_job(body_job);
            clipped.galley(pos2(inner.left(), y), body_galley, palette.muted_foreground);
        }
    }

    if let Some(ext) = &note.extension {
        let ext_font = font(ui.ctx(), 10.0, Weight::Medium);
        let galley = clipped.layout_no_wrap(ext.clone(), ext_font, accent_color);
        let pill_size = galley.size() + vec2(SPACE_8, 2.0);
        let pill_rect = Rect::from_min_size(
            pos2(inner.right() - pill_size.x, inner.bottom() - pill_size.y),
            pill_size,
        );
        clipped.rect_filled(
            pill_rect,
            control_sm_radius(),
            mix(surface_fill, accent_color, if dark { 0.18 } else { 0.12 }),
        );
        clipped.galley(
            pill_rect.center() - galley.size() * 0.5,
            galley,
            accent_color,
        );
    }
}

fn file_badge_style(kind: FileKind) -> (icons::Icon, Option<PluginColor>) {
    match kind {
        FileKind::Pdf => (icons::NOTE, Some(PluginColor::Red)),
        FileKind::Document => (icons::NOTE, Some(PluginColor::Blue)),
        FileKind::Presentation => (icons::FILES, Some(PluginColor::Orange)),
        FileKind::Spreadsheet => (icons::PROJECTS, Some(PluginColor::Green)),
        FileKind::Image => (icons::IMAGE, Some(PluginColor::Purple)),
        FileKind::Other | FileKind::Markdown => (icons::FILE, None),
    }
}

fn paint_file_thumbnail(
    ui: &Ui,
    clipped: &Painter,
    inner: Rect,
    note: &RecentNote,
    surface_fill: Color32,
    palette: &Palette,
    dark: bool,
) {
    let (icon, accent) = file_badge_style(note.file_kind);
    let (tile_fill, tile_border, icon_color) = match accent {
        Some(color) => {
            let tint = plugin_color(ui.ctx(), color);
            (
                mix(surface_fill, tint, if dark { 0.16 } else { 0.11 }),
                mix(surface_fill, tint, if dark { 0.28 } else { 0.22 }),
                tint,
            )
        }
        None => (
            mix(
                surface_fill,
                palette.muted_foreground,
                if dark { 0.14 } else { 0.09 },
            ),
            mix(surface_fill, palette.border, 0.8),
            palette.muted_foreground,
        ),
    };

    let ext_galley = note.extension.as_ref().map(|ext| {
        let mut job = LayoutJob::single_section(
            ext.clone(),
            TextFormat {
                font_id: font(ui.ctx(), SUPPORTING_SIZE, Weight::Medium),
                color: palette.muted_foreground,
                ..Default::default()
            },
        );
        job.wrap = TextWrapping {
            max_width: (inner.width() - SPACE_16).max(1.0),
            max_rows: 1,
            break_anywhere: true,
            ..Default::default()
        };
        clipped.layout_job(job)
    });

    let pill_h = ext_galley
        .as_ref()
        .map_or(0.0, |galley| galley.size().y + SPACE_4);
    let total_h = if ext_galley.is_some() {
        FILE_BADGE_SIDE + SPACE_8 + pill_h
    } else {
        FILE_BADGE_SIDE
    };
    let top = inner.center().y - total_h * 0.5;
    let center_x = inner.center().x;

    let tile_rect = Rect::from_min_size(
        pos2(center_x - FILE_BADGE_SIDE * 0.5, top),
        vec2(FILE_BADGE_SIDE, FILE_BADGE_SIDE),
    );
    clipped.rect(
        tile_rect,
        card_radius(),
        tile_fill,
        Stroke::new(HAIRLINE, tile_border),
        StrokeKind::Inside,
    );
    let icon_rect =
        Rect::from_center_size(tile_rect.center(), vec2(FILE_BADGE_ICON, FILE_BADGE_ICON));
    icons::paint(clipped, icon, icon_rect, icon_color, false);

    if let Some(galley) = ext_galley {
        let text_size = galley.size();
        let pill_w = (text_size.x + SPACE_16).min(inner.width());
        let pill_rect = Rect::from_min_size(
            pos2(center_x - pill_w * 0.5, tile_rect.bottom() + SPACE_8),
            vec2(pill_w, pill_h),
        );
        let pill_fill = mix(
            surface_fill,
            palette.muted_foreground,
            if dark { 0.12 } else { 0.07 },
        );
        clipped.rect_filled(pill_rect, control_sm_radius(), pill_fill);
        let text_pos = pos2(
            pill_rect.center().x - text_size.x * 0.5,
            pill_rect.center().y - text_size.y * 0.5,
        );
        clipped.galley(text_pos, galley, palette.muted_foreground);
    }
}
