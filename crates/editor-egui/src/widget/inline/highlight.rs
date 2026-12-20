use comrak::nodes::AstNode;
use editor_core::offset_types::Grapheme;
use egui::Color32;

use crate::MdRender;
use crate::widget::utils::wrap_layout::{Format, Layout};

impl<'ast> MdRender {
    pub fn background_color_highlight(&self) -> Color32 {
        if self.theme.dark() {
            self.theme.fg().yellow.gamma_multiply(0.24)
        } else {
            self.theme.bg().yellow.gamma_multiply(0.35)
        }
    }

    pub fn text_format_highlight(&self, parent: &AstNode<'_>) -> Format {
        Format {
            background: self.background_color_highlight(),
            ..self.text_format(parent)
        }
    }

    pub fn layout_highlight(
        &self,
        layout: &mut Layout,
        node: &'ast AstNode<'ast>,
        range: (Grapheme, Grapheme),
    ) {
        let fmt = self.text_format_highlight(node.parent().unwrap());
        self.layout_circumfix(layout, node, range, fmt);
    }
}
