use std::f32;

use comrak::nodes::{AstNode, NodeValue};
use editor_core::offset_types::{Grapheme, RangeExt as _};
use editor_core::operation_types::Operation;
use egui::{self, Vec2};

use crate::TouchTarget;
use crate::input::{Event, Location, Region};
use crate::palette::Theme;
use crate::resolvers::EmbedState;
use crate::widget::block::TargetKind;
use crate::widget::utils::NodeValueExt as _;
use crate::widget::utils::wrap_layout::{EmbedKind, EmbedSpec, Format, Layout};
use crate::{MdEdit, MdRender};
use editor_core::images::ImageDims;
use editor_core::links::node_link_url;

/// Side, in points, of the broken-image marker drawn for an image the
/// embedding app can't find.
const MISSING_IMAGE_SIZE: f32 = 48.0;

/// The tallest a document's page is for its width and still fits the
/// view as an image does: an A4 page's height over its width.
const PAGE_FIT_SHAPE: f32 = std::f32::consts::SQRT_2;

/// The button a remote image draws until you load it.
pub const LOAD_IMAGE: &str = "Load image";
/// The button a remote image draws after its load failed.
pub const RETRY_IMAGE: &str = "Retry image";

/// Paints the marker for an image the embedding app can't find: a framed
/// picture crossed out.
pub(crate) fn paint_missing_image(painter: &egui::Painter, rect: egui::Rect, theme: &Theme) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(8),
        egui::Stroke::new(1.0, theme.border()),
        egui::StrokeKind::Inside,
    );

    let side = (rect.width().min(rect.height()) * 0.5).clamp(6.0, 24.0);
    let frame = egui::Rect::from_center_size(rect.center(), Vec2::splat(side));
    let stroke = egui::Stroke::new(1.25, theme.neutral_fg_secondary());
    painter.rect_stroke(frame, 1.0, stroke, egui::StrokeKind::Middle);
    // A hill inside the frame, then a slash through the whole picture.
    painter.line(
        vec![
            frame.left_bottom() + Vec2::new(side * 0.15, -side * 0.2),
            frame.center() + Vec2::new(-side * 0.05, -side * 0.05),
            frame.right_bottom() + Vec2::new(-side * 0.15, -side * 0.2),
        ],
        stroke,
    );
    painter.line_segment(
        [
            frame.right_top() + Vec2::new(side * 0.15, -side * 0.15),
            frame.left_bottom() + Vec2::new(-side * 0.15, side * 0.15),
        ],
        stroke,
    );
}

impl MdRender {
    /// Prefetch textures under `node` so the embed resolver does not drop
    /// them. Used for off-screen neighbors about to scroll into view.
    pub fn warm_images<'a>(&self, node: &'a comrak::nodes::AstNode<'a>) {
        for descendant in node.descendants() {
            if let NodeValue::Image(link) = &descendant.data.borrow().value {
                self.embeds.prefetch(&link.url);
            }
        }
    }
}

impl<'ast> MdRender {
    /// The size, in points, an image's box is laid out from, and what the
    /// box paints: the content at its own size, or the broken-image marker
    /// when the embedding app can't find it.
    pub fn embed_texture_size(&self, url: &str) -> (Vec2, EmbedKind) {
        match self.embeds.state(url) {
            EmbedState::Loading(size) | EmbedState::Loaded(size) | EmbedState::Page(size) => {
                (size, EmbedKind::Image)
            }
            EmbedState::NotFound | EmbedState::NotLoaded | EmbedState::Failed => {
                (Vec2::splat(MISSING_IMAGE_SIZE), EmbedKind::Missing)
            }
        }
    }

    pub fn image_size(&self, texture_size: Vec2, width: f32, requested: ImageDims) -> Vec2 {
        // Constrain the image to fit the renderer with a margin of breathing
        // room. Clamp to non-negative — when the renderer is too small to
        // satisfy the margin (initial frames before viewport is known,
        // zero-height containers), the image collapses to 0 rather than
        // letting negative dimensions corrupt the surrounding block layout.
        let image_max_size = (Vec2::new(self.width, self.viewport_height)
            - Vec2::splat(self.layout.margin))
        .max(Vec2::ZERO);

        // The embedding app gives the size in points, so an image keeps its
        // size beside the text as the zoom and the screen's density change.
        let natural = texture_size;
        let aspect = if natural.x > 0.0 {
            natural.y / natural.x
        } else {
            1.0
        };

        // Obsidian-style explicit dims (`![alt|WxH](url)`) are logical points,
        // not device pixels. They set the box — upscaling past natural size is
        // allowed — but still shrink to fit the viewport, preserving the
        // requested aspect ratio. Width-only keeps the natural aspect.
        if requested.width.is_some() || requested.height.is_some() {
            let target = match (requested.width, requested.height) {
                (Some(w), Some(h)) => Vec2::new(w, h),
                (Some(w), None) => Vec2::new(w, w * aspect),
                (None, Some(h)) if aspect > 0.0 => Vec2::new(h / aspect, h),
                (None, Some(h)) => Vec2::new(h, h),
                (None, None) => unreachable!(),
            };
            let scale = (image_max_size.x / target.x)
                .min(image_max_size.y / target.y)
                .min(1.0);
            return (target * scale).max(Vec2::ZERO);
        }

        // A degenerate texture (a decode with no size yet, a failed one)
        // collapses rather than dividing by zero into NaN geometry.
        if natural.x <= 0.0 || natural.y <= 0.0 {
            return Vec2::ZERO;
        }

        // only shrink images, never stretch beyond their natural size
        let width = width.min(natural.x).min(image_max_size.x);
        let height = (natural.y * width / natural.x).min(image_max_size.y);

        // if height was the binding constraint, recompute width to preserve aspect ratio
        let width = natural.x * height / natural.y;

        Vec2::new(width, height)
    }

    /// The size the embed of `url` lays out at in a block `width` points
    /// wide, with the dimensions `requested` written in the note.
    pub fn embed_size(&self, url: &str, width: f32, requested: ImageDims) -> Vec2 {
        match self.embeds.state(url) {
            EmbedState::Page(size) => self.page_size(size, width, requested),
            _ => self.image_size(self.embed_texture_size(url).0, width, requested),
        }
    }

    /// The size a document's page `size` points large lays out at, as
    /// [`EmbedState::Page`] says. A height written in the note lays it out
    /// as an image.
    pub fn page_size(&self, size: Vec2, width: f32, requested: ImageDims) -> Vec2 {
        if size.y <= size.x * PAGE_FIT_SHAPE || requested.height.is_some() || size.x <= 0.0 {
            return self.image_size(size, width, requested);
        }
        let fitted = self.image_size(Vec2::new(size.x, size.x * PAGE_FIT_SHAPE), width, requested);
        Vec2::new(fitted.x, fitted.x * size.y / size.x)
    }

    /// Logical-point size an `Image` node will render at, constrained
    /// by its block's width and any Obsidian `|WxH` hint. `None` if
    /// `node` isn't an `Image`, has no leaf-block ancestor, or
    /// collapses to zero on the first frame.
    pub fn image_logical_size(&self, node: &'ast AstNode<'ast>) -> Option<Vec2> {
        let url = match &node.data.borrow().value {
            comrak::nodes::NodeValue::Image(link) => link.url.clone(),
            _ => return None,
        };
        let block_ancestor = node
            .ancestors()
            .skip(1)
            .find(|a| a.data.borrow().value.is_leaf_block())?;
        let width = self.width(block_ancestor);
        let size = self.embed_size(&url, width, self.image_dims(node));
        (size.x > 0.0 && size.y > 0.0).then_some(size)
    }

    /// What a remote image's button says while it waits for you to load
    /// it, or after its load failed, or `None` for any other image.
    pub fn remote_image_button(&self, url: &str) -> Option<&'static str> {
        match self.embeds.state(url) {
            EmbedState::NotLoaded => Some(crate::words::word(&self.ctx, LOAD_IMAGE)),
            EmbedState::Failed => Some(crate::words::word(&self.ctx, RETRY_IMAGE)),
            _ => None,
        }
    }

    /// Draws a remote image's button in place of its source.
    pub fn layout_image_button(
        &self,
        layout: &mut Layout,
        source_range: (Grapheme, Grapheme),
        label: &str,
    ) {
        let theme = self.theme;
        let format = Format {
            color: theme.accent(),
            background: theme.muted(),
            border: theme.border(),
            ..self.text_format_document()
        };
        layout.interaction_open(Self::image_load_id_salt(source_range), egui::Sense::click());
        layout.push_override(source_range, label, format);
        layout.interaction_close();
    }

    /// Interaction-response salt for a remote image's button.
    pub fn image_load_id_salt(source_range: (Grapheme, Grapheme)) -> egui::Id {
        egui::Id::unique(("md_image_load", source_range))
    }

    /// Load the remote images whose buttons were pressed this frame, and
    /// show each button to screen readers.
    pub fn handle_image_load_buttons(&self, root: &'ast AstNode<'ast>, ui: &egui::Ui) {
        let mut images: Vec<((Grapheme, Grapheme), String)> = self
            .targets(root)
            .iter()
            .filter(|target| target.kind == TargetKind::Image)
            .map(|target| (target.range, target.url.clone()))
            .collect();
        images.extend(
            self.bounds
                .spans
                .iter()
                .filter_map(|span| match &span.kind {
                    editor_core::spans::SpanKind::ImageEmbed { target, .. } => {
                        Some((span.range, target.clone()))
                    }
                    _ => None,
                }),
        );
        for (range, url) in images {
            let Some(label) = self.remote_image_button(&url) else {
                continue;
            };
            let id = ui.scope_id().with(Self::image_load_id_salt(range));
            let Some(response) = self.interaction_responses.get(&id) else {
                continue;
            };
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if response.hovered() {
                ui.ctx()
                    .output_mut(|o| o.cursor_icon = egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                self.embeds.load(&url);
                ui.ctx().request_repaint();
            }
        }
    }

    /// Collapsed → emit one `InlineItem::Embed` covering the syntax.
    /// Revealed / `disable_images` / multi-line / unsizable → fall
    /// through to `layout_link` so the source bytes render for editing.
    pub fn layout_image(
        &self,
        layout: &mut Layout,
        node: &'ast AstNode<'ast>,
        range: (Grapheme, Grapheme),
    ) {
        let node_range = self.node_range(node);
        let single_line = range.contains_range(&node_range, true, true);
        let revealed = self.range_revealed_interior(node_range);
        if !revealed && single_line && !self.disable_images {
            let url = node_link_url(node);
            if let Some(label) = self.remote_image_button(&url) {
                self.layout_image_button(layout, node_range, label);
                return;
            }
        }
        let collapsed_size = (!self.disable_images && !revealed && single_line)
            .then(|| self.image_logical_size(node))
            .flatten();
        let Some(size) = collapsed_size else {
            self.layout_link(layout, node, range);
            return;
        };
        let url = match &node.data.borrow().value {
            comrak::nodes::NodeValue::Image(link) => link.url.clone(),
            _ => return,
        };
        let (_, kind) = self.embed_texture_size(&url);
        // Always interactive: a plain tap selects, a cmd/keyboard-hidden tap opens.
        layout.interaction_open(
            Self::image_interaction_id_salt(node_range),
            egui::Sense::click(),
        );
        layout.push_embed(EmbedSpec {
            advance: size.x,
            ascent: size.y,
            descent: 0.0,
            source_range: node_range,
            url,
            kind,
        });
        layout.interaction_close();
    }

    /// Interaction-response salt for a rendered image; distinct from
    /// [`Self::link_interaction_id_salt`] so the collapsed-image and
    /// revealed-link handlers don't collide.
    pub fn image_interaction_id_salt(node_range: (Grapheme, Grapheme)) -> egui::Id {
        egui::Id::unique(("md_image", node_range))
    }
}

impl<'ast> MdEdit {
    /// The gesture that *opens* an embed rather than selecting it: a cmd-click
    /// (desktop). Touch taps always select.
    pub fn embed_tap_opens(&self, ui: &egui::Ui) -> bool {
        !self.renderer.touch_mode && ui.ctx().input(|i| i.modifiers.command)
    }

    /// Tap handling for one embed fragment: when `open`, a click opens `url`,
    /// else it selects the node. Registers the fragment rects as a touch
    /// target, whose tap selects the node or (read-only) opens; `salt`
    /// identifies the fragment's `Sense::click` scope. No-op if the embed
    /// wasn't rendered this frame.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_embed_tap(
        &mut self,
        root: &'ast AstNode<'ast>,
        node_range: (Grapheme, Grapheme),
        ui: &egui::Ui,
        id: egui::Id,
        ops: &mut Vec<Operation>,
        url: &str,
        salt: egui::Id,
        open: bool,
    ) -> editor_core::buffer::Response {
        let response = match self
            .renderer
            .interaction_responses
            .get(&ui.scope_id().with(salt))
        {
            Some(r) => r.clone(), // clone to release the `renderer` borrow
            None => return editor_core::buffer::Response::default(),
        };

        let tap = if self.renderer.readonly {
            Event::OpenLink {
                url: url.to_string(),
                wikilink: false,
                new_tab: false,
                from: None,
            }
        } else {
            Event::Select {
                region: node_range.into(),
            }
        };
        self.renderer
            .touch_consume_interaction(ui.scope_id().with(salt), TouchTarget::Tap(tap));

        if open && response.hovered() {
            ui.ctx()
                .output_mut(|o| o.cursor_icon = egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            if open {
                // Only a Cmd-click opens an image, and it asks for a new tab.
                self.renderer.render_events.push(Event::OpenLink {
                    url: url.to_string(),
                    wikilink: false,
                    new_tab: true,
                    from: None,
                });
            } else {
                self.request_focus(ui.ctx(), id);
                let region = Region::BetweenLocations {
                    start: Location::Grapheme(node_range.start()),
                    end: Location::Grapheme(node_range.end()),
                };
                return self.calc_operations(ui.ctx(), root, Event::Select { region }, ops);
            }
        }
        editor_core::buffer::Response::default()
    }

    /// Open or select an inline image clicked this frame (see [`Self::handle_embed_tap`]).
    pub fn handle_image_interactions(
        &mut self,
        root: &'ast AstNode<'ast>,
        ui: &egui::Ui,
        id: egui::Id,
        ops: &mut Vec<Operation>,
    ) -> editor_core::buffer::Response {
        let open = self.embed_tap_opens(ui);
        let mut resp = editor_core::buffer::Response::default();
        for target in self.renderer.targets(root).iter() {
            if target.kind != TargetKind::Image {
                continue;
            }
            let salt = MdRender::image_interaction_id_salt(target.range);
            resp |= self.handle_embed_tap(root, target.range, ui, id, ops, &target.url, salt, open);
        }
        resp
    }
}
