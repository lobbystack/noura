//! The images a note's editor draws: workspace images, read through
//! `app-core`'s containment checks off the UI thread, and remote images,
//! which load only when their Load image button asks. The decoders in
//! `image_decoders` draw both from bytes Noura hands egui. No loader reads
//! a file or the network on its own, and an SVG's references to other
//! files draw nothing. A newer listing of the workspace's files, as after
//! each save of the note, reads again only the images whose file changed,
//! and each keeps drawing until its new read ends. Every note open in a
//! window shares the bytes egui holds for a workspace image, which egui
//! forgets once no open note draws from them. An embed of a PDF draws the
//! page its link names, with an Open in tab button over its corner.
//! `app-core` draws the part of the page in view in tiles on the PDF's own
//! thread, at the screen's pixels for the embed's size, and the embed puts
//! each tile pixel on a screen pixel. An embed of a locked PDF says so
//! beside the button, since only its tab asks for the password.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use app_core::{
    EMBED_WIDTH, EmbedProblem, ImageVersion, NoteLinks, PdfEmbedArea, PdfEmbedState,
    PdfEmbedViewer, PdfTileKey, RemoteImageState, is_remote_image,
};
use editor_egui::resolvers::{EmbedResolver, EmbedState};
use egui::emath::GuiRounding as _;
use egui::{
    Align, Color32, CornerRadius, Id, Label, Layout, Rect, RichText, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, UiBuilder, Vec2, load::SizedTexture, pos2, vec2,
};

use crate::{
    common::NodeBounds,
    kit::{Button, Size, Variant},
    theme::{BODY_SIZE, HAIRLINE, ICON_SMALL, Palette, SPACE_8, SPACE_12, surface_shadow},
};

/// What a note's view and the embeds in its editor share about the PDFs
/// the note embeds.
#[derive(Default)]
pub(crate) struct NotePdfs {
    /// The PDFs whose embed's Open in tab button was pressed, with the
    /// page each one's link names, for the note's view to open after it
    /// draws.
    pub(crate) opens: Mutex<Vec<(String, Option<u32>)>>,
    /// What the embeds show, for `app-core` to draw.
    viewer: Mutex<Option<PdfEmbedViewer>>,
    /// The tiles the embeds uploaded, by the embed's address and the tile.
    tiles: Mutex<HashMap<(String, PdfTileKey), Uploaded>>,
}

/// A tile as uploaded.
struct Uploaded {
    /// The generation of the picture it shows.
    generation: u64,
    texture: TextureHandle,
    /// It drew since the note's last frame ended.
    drawn: bool,
}

impl NotePdfs {
    /// The note's view drew a frame: the tiles that didn't draw in it let
    /// their textures go, and `app-core` forgets the embeds that didn't
    /// show, with the tiles far from those that did.
    pub(crate) fn frame_done(&self) {
        self.tiles
            .lock()
            .unwrap()
            .retain(|_, tile| std::mem::take(&mut tile.drawn));
        if let Some(viewer) = &*self.viewer.lock().unwrap() {
            viewer.frame_done();
        }
    }
}

/// How tall a page of a PDF embed lays out at most, in pixels: the most a
/// side of a page draws. A page narrower than that allows keeps its shape.
const MAX_PAGE_HEIGHT: f32 = 4_194_304.0;

/// The box an image takes while it loads, in points.
const LOADING_SIZE: Vec2 = Vec2::new(48.0, 48.0);

/// The box an embed of a locked PDF takes, in points.
const LOCKED_SIZE: Vec2 = Vec2::new(360.0, 96.0);

/// What an embed of a locked PDF says beside its Open in tab button.
pub(crate) fn locked_pdf(lang: app_core::i18n::Lang) -> &'static str {
    lang.pick(
        "Locked PDF. Open in a tab to unlock.",
        "PDF verrouillé. Ouvrez-le dans un onglet pour le déverrouiller.",
        "PDF bloqueado. Ábrelo en una pestaña para desbloquearlo.",
    )
}

/// Where a workspace image stands.
#[derive(Clone, PartialEq, Eq)]
enum Local {
    Reading,
    /// Handed to egui under this address.
    Ready(String),
    /// Nothing to draw: no such image, or one Noura may not read.
    Missing,
}

/// What a read on another thread found, for the UI thread to hand egui.
enum Found {
    /// The image's bytes, for egui under this address.
    Image {
        address: String,
        bytes: Vec<u8>,
        version: ImageVersion,
    },
    Missing {
        version: Option<ImageVersion>,
    },
}

/// One workspace image of the note.
struct Image {
    state: Local,
    /// The file the newest read or check that the UI thread took in found.
    version: Option<ImageVersion>,
    /// The listing the newest read or check started under, or `None`
    /// before the first read.
    listing: Option<u64>,
    /// A read or check runs on another thread.
    busy: bool,
    /// What a read found that the UI thread hasn't taken in yet.
    found: Option<Found>,
}

/// The workspace images of one note, by the address the note names them
/// with.
type Images = HashMap<String, Image>;

/// The bytes egui holds at one workspace image address.
struct Held {
    /// The version of the file they came from.
    version: ImageVersion,
    /// How many images of open notes draw from them.
    users: usize,
    /// Changes each time egui gets new bytes at the address.
    generation: u64,
}

/// The workspace image bytes egui holds, shared by every note that a
/// context draws.
#[derive(Default)]
struct HeldImages {
    /// The generations handed out so far.
    generations: u64,
    addresses: HashMap<String, Held>,
}

type SharedHeld = Arc<Mutex<HeldImages>>;

/// The workspace image bytes `ctx` holds.
fn held_images(ctx: &egui::Context) -> SharedHeld {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<SharedHeld>(egui::Id::unique("noura-workspace-images"))
            .clone()
    })
}

impl HeldImages {
    /// One image stopped drawing from `address`. egui forgets the bytes
    /// there once no image of an open note draws from them.
    fn release(&mut self, ctx: &egui::Context, address: &str) {
        let Some(held) = self.addresses.get_mut(address) else {
            return;
        };
        held.users = held.users.saturating_sub(1);
        if held.users == 0 {
            self.addresses.remove(address);
            ctx.forget_image(address);
        }
    }
}

/// Loads and paints the images of one note.
pub(crate) struct WorkspaceImages {
    links: NoteLinks,
    ctx: egui::Context,
    local: Arc<Mutex<Images>>,
    held: SharedHeld,
    /// Counts the changes to what this answers.
    seq: Arc<AtomicU64>,
    /// The addresses whose image was measured, with the generation of
    /// the workspace image bytes measured.
    decoded: Mutex<HashMap<String, Option<u64>>>,
    /// Remote images whose bytes egui holds.
    included: Mutex<Vec<String>>,
    /// The addresses of the note's embeds of locked PDFs.
    locked_pdfs: Mutex<HashSet<String>>,
    /// What the note's view shares about its PDF embeds.
    pdfs: Arc<NotePdfs>,
}

/// The extension egui's decoders recognize for a content type.
fn extension(content_type: &str) -> &'static str {
    match content_type {
        "image/svg+xml" => "svg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/jpeg" => "jpg",
        "image/bmp" => "bmp",
        "image/avif" => "avif",
        _ => "png",
    }
}

impl WorkspaceImages {
    pub(crate) fn new(links: NoteLinks, ctx: egui::Context, pdfs: Arc<NotePdfs>) -> Self {
        crate::image_decoders::install(&ctx);
        let wake = ctx.clone();
        *pdfs.viewer.lock().unwrap() = Some(links.pdf_embed_viewer(move || wake.request_repaint()));
        Self {
            links,
            held: held_images(&ctx),
            ctx,
            local: Arc::default(),
            seq: Arc::default(),
            decoded: Mutex::default(),
            included: Mutex::default(),
            locked_pdfs: Mutex::default(),
            pdfs,
        }
    }

    /// What the PDF embed of `url` shows: a page lays out from its size,
    /// 1,200 pixels wide as an image that size would.
    fn pdf_state(&self, url: &str) -> EmbedState {
        let state = self.links.pdf_embed(url);
        let locked = state == Some(PdfEmbedState::Problem(EmbedProblem::Locked));
        if locked {
            self.locked_pdfs.lock().unwrap().insert(url.to_owned());
        } else {
            self.locked_pdfs.lock().unwrap().remove(url);
        }
        match state {
            // A box that keeps the Open in tab button, whose tab asks for
            // the password.
            Some(PdfEmbedState::Problem(EmbedProblem::Locked)) => EmbedState::Loaded(LOCKED_SIZE),
            None | Some(PdfEmbedState::Problem(_)) => EmbedState::NotFound,
            // A Letter page's shape, until the PDF opens. A page lays out
            // `EMBED_WIDTH` of this screen's pixels wide.
            Some(PdfEmbedState::Opening) => EmbedState::Loading(
                vec2(EMBED_WIDTH, EMBED_WIDTH * 11.0 / 8.5) / self.ctx.pixels_per_point(),
            ),
            Some(PdfEmbedState::Page {
                size: [width, height],
                ..
            }) => {
                let shape = height / width.max(f32::MIN_POSITIVE);
                let laid_out = vec2(EMBED_WIDTH, EMBED_WIDTH * shape);
                // A page of a sliver of a point across would lay out
                // millions of points tall.
                EmbedState::Page(
                    laid_out * (MAX_PAGE_HEIGHT / laid_out.y).min(1.0)
                        / self.ctx.pixels_per_point(),
                )
            }
        }
    }

    /// Paint the page the PDF embed of `url` shows in `rect`: white, under
    /// the tiles `app-core` drew of the part in view. Each tile drawn for
    /// the embed's size puts a pixel on each of the screen's; tiles drawn
    /// for another size stretch under them until those arrive.
    fn paint_page(&self, ui: &mut Ui, url: &str, rect: Rect, rounding: CornerRadius) {
        let Some(PdfEmbedState::Page {
            size: [width, _], ..
        }) = self.links.pdf_embed(url)
        else {
            return;
        };
        if width <= 0.0 || rect.width() <= 0.0 {
            return;
        }
        let palette = Palette::of(ui.ctx());
        let dark = ui.visuals().dark_mode;
        let pixels_per_point = ui.ctx().pixels_per_point();
        // The page's corner sits on a pixel, so each tile's pixels fall
        // on the screen's.
        let corner = rect.min.round_to_pixels(pixels_per_point);
        let rect = Rect::from_min_size(corner, rect.size());
        ui.painter()
            .add(surface_shadow(dark).as_shape(rect, rounding));
        ui.painter().rect_filled(rect, rounding, Color32::WHITE);
        let clip = ui.clip_rect().intersect(rect);
        // The page draws as many pixels wide as the embed covers on the
        // screen, a whole number.
        let across = (rect.width() * pixels_per_point).round().max(1.0);
        let density = across / width;
        // Points on the screen per point of the page.
        let scale = density / pixels_per_point;
        let area = PdfEmbedArea {
            left: (clip.left() - corner.x) / scale,
            top: (clip.top() - corner.y) / scale,
            width: clip.width() / scale,
            height: clip.height() / scale,
            density,
        };
        let tiles = {
            let viewer = self.pdfs.viewer.lock().unwrap();
            let Some(viewer) = &*viewer else {
                return;
            };
            self.links.pdf_embed_tiles(url, viewer, area)
        };
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        child.set_clip_rect(clip);
        let mut uploaded = self.pdfs.tiles.lock().unwrap();
        for tile in &tiles {
            let points = if tile.key.density().to_bits() == density.to_bits() {
                1.0 / pixels_per_point
            } else {
                scale / tile.key.density()
            };
            let place = Rect::from_min_size(
                corner + vec2(tile.x as f32, tile.y as f32) * points,
                vec2(tile.picture.width as f32, tile.picture.height as f32) * points,
            );
            let clipped = place.intersect(rect);
            if !clipped.is_positive() || !clip.intersects(clipped) {
                continue;
            }
            let key = (url.to_owned(), tile.key);
            let fresh = uploaded
                .get(&key)
                .is_none_or(|old| old.generation != tile.picture.generation);
            if fresh {
                let Some(image) = crate::pdf_view::picture_image(&tile.picture) else {
                    continue;
                };
                let texture =
                    self.ctx
                        .load_texture("pdf-embed-tile", image, TextureOptions::LINEAR);
                uploaded.insert(
                    key.clone(),
                    Uploaded {
                        generation: tile.picture.generation,
                        texture,
                        drawn: false,
                    },
                );
            }
            let Some(tile) = uploaded.get_mut(&key) else {
                continue;
            };
            tile.drawn = true;
            let uv = Rect::from_min_max(
                pos2(
                    (clipped.left() - place.left()) / place.width(),
                    (clipped.top() - place.top()) / place.height(),
                ),
                pos2(
                    (clipped.right() - place.left()) / place.width(),
                    (clipped.bottom() - place.top()) / place.height(),
                ),
            );
            let tile_rounding = CornerRadius {
                nw: if (clipped.left() - rect.left()).abs() < 0.5
                    && (clipped.top() - rect.top()).abs() < 0.5
                {
                    rounding.nw
                } else {
                    0
                },
                ne: if (clipped.right() - rect.right()).abs() < 0.5
                    && (clipped.top() - rect.top()).abs() < 0.5
                {
                    rounding.ne
                } else {
                    0
                },
                sw: if (clipped.left() - rect.left()).abs() < 0.5
                    && (clipped.bottom() - rect.bottom()).abs() < 0.5
                {
                    rounding.sw
                } else {
                    0
                },
                se: if (clipped.right() - rect.right()).abs() < 0.5
                    && (clipped.bottom() - rect.bottom()).abs() < 0.5
                {
                    rounding.se
                } else {
                    0
                },
            };
            egui::Image::from_texture(SizedTexture::new(tile.texture.id(), clipped.size()))
                .uv(uv)
                .corner_radius(tile_rounding)
                .paint_at(&child, clipped);
        }
        drop(uploaded);
        ui.painter().rect_stroke(
            rect,
            rounding,
            Stroke::new(HAIRLINE, palette.border),
            StrokeKind::Inside,
        );
    }

    /// Paint the PDF embed of `url` in `rect`, with its Open in tab button.
    fn show_pdf(&self, ui: &mut Ui, url: &str, rect: Rect, rounding: CornerRadius) {
        let lang = crate::common::lang(ui.ctx());
        let Some((path, page)) = self.links.pdf_link(url) else {
            return;
        };
        let palette = Palette::of(ui.ctx());
        let dark = ui.visuals().dark_mode;
        let locked = self.locked_pdfs.lock().unwrap().contains(url);
        let button_widget =
            Button::new(lang.pick("Open in tab", "Ouvrir dans un onglet", "Abrir en pestaña"))
                .variant(Variant::Outline)
                .size(Size::Sm);
        let button_size = vec2(button_widget.measure(ui), crate::theme::ROW_HEIGHT);
        if locked {
            ui.painter()
                .add(surface_shadow(dark).as_shape(rect, rounding));
            ui.painter().rect(
                rect,
                rounding,
                palette.muted,
                Stroke::new(HAIRLINE, palette.border),
                StrokeKind::Inside,
            );
            let text_rect = Rect::from_min_max(
                rect.left_top() + vec2(SPACE_12, SPACE_8),
                rect.right_bottom() - vec2(button_size.x + SPACE_12 + SPACE_8, SPACE_8),
            );
            if text_rect.is_positive() {
                ui.bounded_scope(
                    UiBuilder::new()
                        .id_salt(("locked", url))
                        .max_rect(text_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(ICON_SMALL), egui::Sense::hover());
                        crate::pdf_view::paint_lock(
                            ui.painter(),
                            icon_rect,
                            palette.muted_foreground,
                        );
                        ui.add(
                            Label::new(
                                RichText::new(locked_pdf(crate::common::lang(ui.ctx())))
                                    .size(BODY_SIZE)
                                    .color(palette.muted_foreground),
                            )
                            .wrap(),
                        );
                    },
                );
            }
        } else {
            self.paint_page(ui, url, rect, rounding);
        }
        let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let button_rect = Rect::from_min_size(
            pos2(
                rect.right() - button_size.x - SPACE_8,
                if locked {
                    rect.center().y - button_size.y * 0.5
                } else {
                    rect.top() + SPACE_8
                },
            ),
            button_size,
        );
        let focus_key = Id::unique(("pdf-embed-open-focus", url));
        let had_focus = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(focus_key))
            .unwrap_or(false);
        let hovered = ui.rect_contains_pointer(rect);
        let target_opacity = if locked || hovered || had_focus {
            1.0
        } else {
            0.0
        };
        let opacity = if locked || crate::theme::prefers_reduced_motion(ui.ctx()) {
            target_opacity
        } else {
            ui.ctx().animate_value_with_time(
                Id::unique(("pdf-embed-open-alpha", url)),
                target_opacity,
                crate::theme::anim_time(ui.ctx(), 0.12),
            )
        };
        let response = ui
            .push_id(url, |ui| {
                let mut button_ui = ui.new_child(UiBuilder::new().max_rect(button_rect));
                button_ui.set_opacity(opacity);
                if !locked && opacity > 0.01 {
                    button_ui.painter().add(
                        surface_shadow(dark)
                            .as_shape(button_rect, crate::theme::control_sm_radius()),
                    );
                }
                button_widget.show(&mut button_ui)
            })
            .inner
            .accessible_name(app_core::format_in!(
                lang,
                "Open {name} in a tab",
                "Ouvrir {name} dans un onglet",
                "Abrir {name} en una pestaña"
            ));
        let has_focus = response.has_focus();
        if has_focus != had_focus {
            ui.ctx()
                .data_mut(|data| data.insert_temp(focus_key, has_focus));
            ui.ctx().request_repaint();
        }
        if response.clicked() {
            self.pdfs.opens.lock().unwrap().push((path, page));
            self.ctx.request_repaint();
        }
    }

    /// The address egui knows the image at `url` by, once its bytes are in
    /// hand, or the state to report until then.
    fn address(&self, url: &str) -> Result<String, EmbedState> {
        if is_remote_image(url) {
            return match self.links.remote_image(url) {
                RemoteImageState::NotLoaded => Err(EmbedState::NotLoaded),
                RemoteImageState::Loading => Err(EmbedState::Loading(LOADING_SIZE)),
                RemoteImageState::Failed(_) => Err(EmbedState::Failed),
                RemoteImageState::Loaded(image) => {
                    let address = format!(
                        "bytes://noura-remote/{:x}.{}",
                        hash(url),
                        extension(&image.content_type)
                    );
                    let mut included = self.included.lock().unwrap();
                    if !included.contains(&address) {
                        self.ctx.include_bytes(address.clone(), image.bytes.clone());
                        included.push(address.clone());
                    }
                    Ok(address)
                }
            };
        }
        let listing = self.links.seq();
        let mut images = self.local.lock().unwrap();
        self.hand_over(&mut images, url);
        let image = images.entry(url.to_owned()).or_insert_with(|| Image {
            state: Local::Reading,
            version: None,
            listing: None,
            busy: false,
            found: None,
        });
        if image.listing != Some(listing) && !image.busy {
            // The first read, or a check after a newer listing.
            let known = image.listing.map(|_| image.version.clone());
            image.listing = Some(listing);
            image.busy = true;
            self.read(url, known);
        }
        match &image.state {
            Local::Ready(address) => Ok(address.clone()),
            Local::Missing => Err(EmbedState::NotFound),
            Local::Reading => Err(EmbedState::Loading(LOADING_SIZE)),
        }
    }

    /// Take in what a read of the image at `url` found. egui gets the
    /// bytes unless it holds that version of the file already, for this
    /// note or another.
    fn hand_over(&self, images: &mut Images, url: &str) {
        let Some(image) = images.get_mut(url) else {
            return;
        };
        let Some(found) = image.found.take() else {
            return;
        };
        let mut held = self.held.lock().unwrap();
        let state = match found {
            Found::Image {
                address,
                bytes,
                version,
            } => {
                let same = held
                    .addresses
                    .get(&address)
                    .is_some_and(|held| held.version == version);
                if !same {
                    // Notes that draw an older version of the file draw
                    // this one now, and read it again after their next
                    // listing.
                    self.ctx.forget_image(&address);
                    self.ctx.include_bytes(address.clone(), bytes);
                    held.generations += 1;
                    let generation = held.generations;
                    let users = held.addresses.get(&address).map_or(0, |held| held.users);
                    held.addresses.insert(
                        address.clone(),
                        Held {
                            version: version.clone(),
                            users,
                            generation,
                        },
                    );
                }
                if let Some(held) = held.addresses.get_mut(&address) {
                    held.users += 1;
                }
                image.version = Some(version);
                Local::Ready(address)
            }
            Found::Missing { version } => {
                image.version = version;
                Local::Missing
            }
        };
        if let Local::Ready(old) = std::mem::replace(&mut image.state, state) {
            held.release(&self.ctx, &old);
        }
    }

    /// Read the workspace image at `url` on another thread. When `known`
    /// holds the version an earlier read found, the thread first checks
    /// the file and reads it only when its version changed.
    fn read(&self, url: &str, known: Option<Option<ImageVersion>>) {
        let links = self.links.clone();
        let local = Arc::clone(&self.local);
        let seq = Arc::clone(&self.seq);
        let ctx = self.ctx.clone();
        let url = url.to_owned();
        std::thread::spawn(move || {
            let version = links.image_version(&url);
            let unchanged = known.is_some_and(|known| known == version);
            let read = if unchanged {
                None
            } else {
                Some(version.as_ref().and_then(|_| links.image(&url)))
            };
            let mut images = local.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(image) = images.get_mut(&url) else {
                return;
            };
            image.busy = false;
            let Some(read) = read else {
                return;
            };
            image.found = Some(match read {
                Some(read) => Found::Image {
                    address: format!("bytes://noura-image/{}", read.path),
                    bytes: read.bytes,
                    version: read.version,
                },
                None => Found::Missing { version },
            });
            drop(images);
            seq.fetch_add(1, Ordering::SeqCst);
            ctx.request_repaint();
        });
    }
}

impl Drop for WorkspaceImages {
    /// A closed note stops drawing its images.
    fn drop(&mut self) {
        let images = self.local.lock().unwrap_or_else(PoisonError::into_inner);
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        for image in images.values() {
            if let Local::Ready(address) = &image.state {
                held.release(&self.ctx, address);
            }
        }
    }
}

fn hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl EmbedResolver for WorkspaceImages {
    fn state(&self, url: &str) -> EmbedState {
        if self.links.pdf_link(url).is_some() {
            return self.pdf_state(url);
        }
        let address = match self.address(url) {
            Ok(address) => address,
            Err(state) => return state,
        };
        // The size alone: the image draws at the pixels its box covers.
        match crate::image_decoders::natural_size(&self.ctx, &address) {
            Ok(Some(size)) => {
                // Another note may have handed egui new bytes here.
                let generation = self
                    .held
                    .lock()
                    .unwrap()
                    .addresses
                    .get(&address)
                    .map(|held| held.generation);
                let mut decoded = self.decoded.lock().unwrap();
                if decoded.get(&address) != Some(&generation) {
                    decoded.insert(address, generation);
                    self.seq.fetch_add(1, Ordering::SeqCst);
                }
                EmbedState::Loaded(size)
            }
            Ok(None) => EmbedState::Loading(LOADING_SIZE),
            Err(_) => EmbedState::NotFound,
        }
    }

    fn show(&self, ui: &mut Ui, url: &str, rect: Rect, rounding: CornerRadius) {
        if self.links.pdf_link(url).is_some() {
            self.show_pdf(ui, url, rect, rounding);
            return;
        }
        if let Ok(address) = self.address(url) {
            egui::Image::new(address)
                .corner_radius(rounding)
                .paint_at(ui, rect);
        }
    }

    fn prefetch(&self, url: &str) {
        if self.links.pdf_link(url).is_some() {
            let _ = self.pdf_state(url);
        } else if !is_remote_image(url) {
            let _ = self.address(url);
        }
    }

    fn load(&self, url: &str) {
        let ctx = self.ctx.clone();
        self.links
            .load_remote_image(url, move || ctx.request_repaint());
        self.seq.fetch_add(1, Ordering::SeqCst);
    }

    fn seq(&self) -> u64 {
        self.seq.load(Ordering::SeqCst)
            ^ self.links.remote_seq().rotate_left(16)
            ^ self.links.pdf_embeds_seq().rotate_left(28)
            ^ self.links.seq().rotate_left(40)
    }
}
