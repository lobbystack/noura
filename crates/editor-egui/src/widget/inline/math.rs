use comrak::nodes::{AstNode, NodeValue};
use editor_core::offset_types::{Grapheme, IntoRangeExt as _, RangeExt as _};

use crate::MdRender;
use crate::widget::utils::wrap_layout::{EmbedKind, EmbedSpec, Format, Layout};

pub(crate) const INLINE_MATH_PAD_X: f32 = 2.0;
const INLINE_MATH_SCALE: f32 = 1.08;
const INLINE_DISPLAY_MATH_SCALE: f32 = 1.18;

impl<'ast> MdRender {
    /// Math draws as its source, in monospace italics: the text stays as
    /// written and only the dollar signs hide away from the caret.
    pub fn text_format_math(&self, parent: &AstNode<'_>) -> Format {
        Format {
            italic: true,
            color: self.theme.fg().magenta,
            ..self.text_format_code_block(parent)
        }
    }

    pub fn layout_math(
        &self,
        layout: &mut Layout,
        node: &'ast AstNode<'ast>,
        range: (Grapheme, Grapheme),
    ) {
        let node_range = self.node_range(node);
        // Display math spans lines, and each line lays out on its own.
        if node_range.trim(&range).is_empty() {
            return;
        }
        let [open, close] = self.math_delimiters(node);
        let reveal = self.node_revealed(node);
        let parent = node.parent().unwrap();
        let format = self.text_format_math(parent);

        if !reveal
            && node_range.contains_range(&node_range.trim(&range), true, true)
            && node_range.start() >= range.start()
            && node_range.end() <= range.end()
            && let NodeValue::Math(math) = &node.data.borrow().value
        {
            let base_size = self.layout.row_height;
            let font_size = if math.display_math {
                base_size * INLINE_DISPLAY_MATH_SCALE
            } else {
                base_size * INLINE_MATH_SCALE
            };
            let raw_range = (open.end(), close.start().max(open.end()));
            let latex = &self.buffer[raw_range];
            if let Some(metrics) = self.math.measure(latex, math.display_math, font_size) {
                let pad_x = if math.display_math {
                    0.0
                } else {
                    INLINE_MATH_PAD_X
                };
                let max_width = (self.width(parent) - 2.0 * pad_x).max(1.0);
                let scale = if metrics.width > max_width {
                    max_width / metrics.width
                } else {
                    1.0
                };
                let scaled_size = font_size * scale;
                let color = self.theme.neutral_fg();
                layout.push_embed(EmbedSpec {
                    advance: metrics.width * scale + 2.0 * pad_x,
                    ascent: metrics.ascent * scale,
                    descent: metrics.descent * scale,
                    source_range: node_range,
                    url: latex.to_owned(),
                    kind: EmbedKind::Math {
                        display: math.display_math,
                        font_size_bits: scaled_size.to_bits(),
                        color,
                    },
                });
                return;
            }
        }

        let source = (open.end(), close.start().max(open.end())).trim(&range);
        // Each part trimmed to this line, in source order.
        let delimiter = |layout: &mut Layout, part: (Grapheme, Grapheme), anchor: Grapheme| {
            let part = part.trim(&range);
            if part.is_empty() {
                return;
            }
            if reveal {
                layout.push_source(part, &self.buffer[part], self.text_format_syntax());
            } else {
                layout.push_override(anchor.into_range(), "", self.text_format_syntax());
            }
        };
        delimiter(layout, open, open.start());
        if !source.is_empty() {
            layout.push_source(source, &self.buffer[source], format);
        }
        delimiter(layout, close, close.end());
    }
}
