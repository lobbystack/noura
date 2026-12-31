//! The block an `![[note]]` alone on its line draws: the note's title over
//! the start of its text, formatted as the note itself draws.
//!
//! A read-only renderer of its own lays the text out. It answers no embed,
//! so an embed inside an embedded note, the note itself included, draws as
//! a link, and it loads no image. What it drew then stands for the embed's
//! source: a click in the block puts the caret there, unless it's on a
//! link, which opens as the page's own links do, from the embedded note.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use comrak::nodes::AstNode;
use editor_core::offset_types::RangeExt as _;
use editor_core::resolvers::{EmbeddedNote, LinkResolver, LinkState, ResolvedLink};
use editor_core::spans::{InlineSpan, SpanKind};
use egui::{Pos2, Ui, UiBuilder};

use crate::MdRender;
use crate::input::Event;
use crate::widget::block::TargetKind;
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
    path: String,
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

/// A link drawn in an embedded note's text.
pub(crate) struct EmbeddedLink {
    /// Its interaction scope among the page's fragments.
    pub(crate) salt: egui::Id,
    url: String,
    wikilink: bool,
    /// The embedded note's path.
    from: String,
}

impl EmbeddedLink {
    pub(crate) fn open(&self, new_tab: bool) -> Event {
        Event::OpenLink {
            url: self.url.clone(),
            wikilink: self.wikilink,
            new_tab,
            from: Some(self.from.clone()),
        }
    }
}

/// Answers for the links in an embedded note's text, which lead from that
/// note, and for no embed.
struct EmbeddedLinks(Option<Box<dyn LinkResolver>>);

impl LinkResolver for EmbeddedLinks {
    fn resolve_link(&self, url: &str) -> Option<ResolvedLink> {
        self.0.as_ref()?.resolve_link(url)
    }

    fn resolve_wikilink(&self, title: &str) -> Option<String> {
        self.0.as_ref()?.resolve_wikilink(title)
    }

    fn link_state(&self, url: &str) -> LinkState {
        let links = self.0.as_ref();
        links.map_or(LinkState::Normal, |links| links.link_state(url))
    }

    fn wikilink_state(&self, title: &str) -> LinkState {
        let links = self.0.as_ref();
        links.map_or(LinkState::Normal, |links| links.wikilink_state(title))
    }

    fn seq(&self) -> u64 {
        self.0.as_ref().map_or(0, |links| links.seq())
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
            path: note.path.clone(),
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
            renderer.doc.link_resolver =
                Box::new(EmbeddedLinks(self.link_resolver.embedded_links(&note.path)));
            renderer.embedded = true;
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
        let (fragments, text_areas, deco_lines, bg_shapes, rows, links) =
            self.with_embedded_text(note, width, |renderer, root| {
                renderer.show_block(ui, root, below);
                // Only links take a press of their own.
                renderer.block_boxes.clear();
                renderer.touch_targets.clear();
                let links = renderer.drawn_links(root);
                (
                    std::mem::take(&mut renderer.fragments),
                    std::mem::take(&mut renderer.text_areas),
                    std::mem::take(&mut renderer.deco_lines),
                    std::mem::take(&mut renderer.block_bg_shapes),
                    std::mem::take(&mut renderer.bounds.wrap_lines).len(),
                    links,
                )
            });
        self.text_areas.extend(text_areas);
        self.deco_lines.extend(deco_lines);
        self.block_bg_shapes.extend(bg_shapes);
        // A touch has the block's source to edit, as anywhere in it.
        let opens = !self.touch_mode;
        let salt = |link: egui::Id| egui::Id::unique(("md_embedded_link", span.range, link));
        if opens {
            self.embedded_links
                .extend(links.into_iter().map(|(link, url, wikilink)| EmbeddedLink {
                    salt: salt(link),
                    url,
                    wikilink,
                    from: note.path.clone(),
                }));
        }
        let end = (span.range.end(), span.range.end());
        for mut fragment in fragments {
            fragment.source_range = end;
            fragment.atomic = true;
            fragment.interaction = fragment
                .interaction
                .filter(|_| opens)
                .map(|(link, sense)| (salt(link), sense));
            match &mut fragment.content {
                FragmentContent::Glyphs {
                    cluster_advances, ..
                } => cluster_advances.clear(),
                FragmentContent::BiDiRun { clusters, .. } => clusters.clear(),
                _ => {}
            }
            self.fragments.push(fragment);
        }
        for _ in 0..rows {
            self.bounds.wrap_lines.push(end);
        }
    }

    /// The links and the embeds this drew as links, each with its
    /// interaction scope, its target and whether it's a wikilink.
    fn drawn_links(&self, root: &'ast AstNode<'ast>) -> Vec<(egui::Id, String, bool)> {
        let scopes = self.fragments.iter().filter_map(|drawn| drawn.interaction);
        let drawn: HashSet<egui::Id> = scopes.map(|(salt, _)| salt).collect();
        if drawn.is_empty() {
            return Vec::new();
        }
        let targets = self.targets(root);
        let links = targets
            .iter()
            .map(|link| (link.range, &link.url, link.kind == TargetKind::WikiLink));
        let embeds = self
            .bounds
            .spans
            .iter()
            .filter_map(|span| match &span.kind {
                SpanKind::Embed { target, .. } | SpanKind::ImageEmbed { target, .. } => {
                    Some((span.range, target, true))
                }
                _ => None,
            });
        links
            .chain(embeds)
            .map(|(range, url, wikilink)| (Self::link_interaction_id_salt(range), url, wikilink))
            .filter(|(salt, ..)| drawn.contains(salt))
            .map(|(salt, url, wikilink)| (salt, url.clone(), wikilink))
            .collect()
    }
}
