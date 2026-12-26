//! The block an `![[note]]` alone on its line draws: the note's title over
//! the start of its text, formatted as the note itself draws.
//!
//! A read-only renderer of its own lays the text out. It answers no embed,
//! so an embed inside an embedded note, the note itself included, draws as
//! a link, and it loads no image. What it drew then stands for the embed's
//! source: a click anywhere in the block puts the caret there.

use std::cell::RefCell;
use std::collections::HashMap;

use comrak::nodes::AstNode;
use editor_core::offset_types::RangeExt as _;
use editor_core::resolvers::{EmbeddedNote, LinkResolver, LinkState, ResolvedLink};
use editor_core::spans::InlineSpan;
use egui::{Pos2, Ui, UiBuilder};

use crate::MdRender;
use crate::widget::utils::wrap_layout::{
    FontFamily, Format, FragmentContent, WRAP_KEEP_PASSES, WrapUnitLayout,
};

/// Renderers of embedded notes' text, kept while they draw, so a frame
/// doesn't parse the text again.
#[derive(Default)]
pub(crate) struct EmbeddedNotes(RefCell<HashMap<Key, Kept>>);

/// An embedded note's text and what its layout depends on.
#[derive(PartialEq, Eq, Hash)]
struct Key {
    text: String,
    width: u32,
    row_height: u32,
    pixels_per_point: u32,
    font: FontFamily,
}

struct Kept {
    renderer: Box<MdRender>,
    /// The pass that last used it.
    pass: u64,
}

/// Draws an embedded note's links as links and its embeds as links. They
/// lead from the embedded note, not from the one that shows it, so whether
/// their targets exist isn't known here.
struct EmbeddedLinks;

impl LinkResolver for EmbeddedLinks {
    fn resolve_link(&self, _url: &str) -> Option<ResolvedLink> {
        None
    }

    fn resolve_wikilink(&self, _title: &str) -> Option<String> {
        None
    }

    fn link_state(&self, _url: &str) -> LinkState {
        LinkState::Normal
    }

    fn wikilink_state(&self, _title: &str) -> LinkState {
        LinkState::Normal
    }
}

impl<'ast> MdRender {
    /// How wide an embed block's inside is.
    fn embed_block_width(&self, node: &'ast AstNode<'ast>) -> f32 {
        (self.width(node) - 2.0 * self.layout.block_padding).max(0.0)
    }

    fn embed_block_title(
        &self,
        node: &'ast AstNode<'ast>,
        span: &InlineSpan,
        note: &EmbeddedNote,
    ) -> std::sync::Arc<WrapUnitLayout> {
        self.compute_override_section_layout_new(
            span.range,
            &note.title,
            self.embed_block_width(node),
            self.layout.row_height,
            Format {
                bold: true,
                ..self.text_format(node)
            },
        )
    }

    /// Runs `work` with the renderer of `note`'s text at `width`, and the
    /// text's tree.
    fn with_embedded_text<T>(
        &self,
        note: &EmbeddedNote,
        width: f32,
        work: impl for<'a> FnOnce(&mut MdRender, &'a AstNode<'a>) -> T,
    ) -> T {
        let pass = self.ctx.cumulative_pass_nr();
        let mut notes = self.embedded_notes.0.borrow_mut();
        notes.retain(|_, kept| pass.saturating_sub(kept.pass) <= WRAP_KEEP_PASSES);
        // Blank lines around the text would only pad the block.
        let text = note.text.trim_start_matches(['\n', '\r']).trim_end();
        let key = Key {
            text: text.to_owned(),
            width: width.to_bits(),
            row_height: self.layout.row_height.to_bits(),
            pixels_per_point: self.ctx.pixels_per_point().to_bits(),
            font: self.body_font,
        };
        let kept = notes.entry(key).or_insert_with(|| {
            let mut renderer = MdRender::new(self.ctx.clone(), text, "md", true);
            renderer.layout = self.layout.clone();
            renderer.touch_mode = self.touch_mode;
            renderer.body_font = self.body_font;
            renderer.doc.disable_images = true;
            renderer.doc.link_resolver = Box::new(EmbeddedLinks);
            renderer.set_width(width);
            Kept {
                renderer: Box::new(renderer),
                pass,
            }
        });
        kept.pass = pass;
        let renderer = &mut *kept.renderer;
        renderer.theme = self.theme;
        renderer.dark_mode = self.dark_mode;
        let ast = renderer.take_ast();
        let result = ast.with_root(|root| work(renderer, root));
        renderer.put_ast(ast);
        result
    }

    pub(crate) fn height_embed_block(
        &self,
        node: &'ast AstNode<'ast>,
        span: &InlineSpan,
        note: &EmbeddedNote,
    ) -> f32 {
        let title = self.embed_block_title(node, span, note);
        let text = self.with_embedded_text(note, self.embed_block_width(node), |renderer, root| {
            renderer.height(root)
        });
        // The title stands apart from the text as one block does from another.
        2.0 * self.layout.block_padding + title.height + self.layout.block_spacing + text
    }

    pub(crate) fn show_embed_block(
        &mut self,
        ui: &mut Ui,
        node: &'ast AstNode<'ast>,
        top_left: Pos2,
        span: &InlineSpan,
        note: &EmbeddedNote,
    ) {
        let height = self.height_embed_block(node, span, note);
        let rect = egui::Rect::from_min_size(top_left, egui::vec2(self.width(node), height));
        let theme = self.theme;
        ui.painter().rect(
            rect,
            egui::CornerRadius::same(8),
            theme.muted().gamma_multiply(0.5),
            egui::Stroke::new(1.0, theme.border()),
            egui::StrokeKind::Inside,
        );
        let title = self.embed_block_title(node, span, note);
        let inside = top_left + egui::Vec2::splat(self.layout.block_padding);
        self.show_wrap_layout(ui, inside, &title);

        let below = inside + egui::vec2(0.0, title.height + self.layout.block_spacing);
        // Two embeds in one paragraph can show the same text.
        let ui = &mut ui.new_child(
            UiBuilder::new()
                .id_salt(("md_embedded_note", span.range))
                .max_rect(rect),
        );
        let width = self.embed_block_width(node);
        let (fragments, text_areas, deco_lines, rows) =
            self.with_embedded_text(note, width, |renderer, root| {
                renderer.show_block(ui, root, below);
                // Nothing in the block takes a press of its own.
                renderer.block_boxes.clear();
                renderer.touch_targets.clear();
                (
                    std::mem::take(&mut renderer.fragments),
                    std::mem::take(&mut renderer.text_areas),
                    std::mem::take(&mut renderer.deco_lines),
                    std::mem::take(&mut renderer.bounds.wrap_lines).len(),
                )
            });
        self.text_areas.extend(text_areas);
        self.deco_lines.extend(deco_lines);
        let end = (span.range.end(), span.range.end());
        for mut fragment in fragments {
            fragment.source_range = end;
            fragment.atomic = true;
            fragment.interaction = None;
            if let FragmentContent::Glyphs {
                cluster_advances, ..
            } = &mut fragment.content
            {
                cluster_advances.clear();
            }
            self.fragments.push(fragment);
        }
        for _ in 0..rows {
            self.bounds.wrap_lines.push(end);
        }
    }
}
