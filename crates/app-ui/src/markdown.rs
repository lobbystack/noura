//! Markdown that plugins hand Noura, drawn with egui widgets in the theme's
//! type scale. It parses with comrak, the editor's parser.
//!
//! Images show as their description and never load, so a plugin can't
//! reach a network host or a local file it didn't declare through an image
//! address. HTML shows as its text. Links open through `app-core`: a web
//! address in the browser, and a `[[link]]` or a relative one as a file of
//! the workspace.
//!
//! A plugin's Markdown may nest as deep as it likes, so nothing here
//! recurses once per level of the document: blocks nest at most
//! [`MAX_NESTING`] deep, and inline content is walked with a loop.

use std::sync::Arc;

use comrak::{
    Arena, Options,
    arena_tree::NodeEdge,
    nodes::{AstNode, ListType, NodeValue},
};
use egui::{
    Align, CornerRadius, Frame, Label, Layout, Margin, Rect, RichText, Shape, Stroke, Ui,
    UiBuilder,
    cache::{ComputerMut, FrameCache},
    pos2,
};

use crate::common::NodeBounds as _;
use crate::selection;
use crate::theme::{
    BODY_SIZE, HAIRLINE, LARGE_TITLE_SIZE, Palette, SPACE_4, SPACE_8, SPACE_12, SPACE_24,
    SUBHEADING_SIZE, TITLE_SIZE, card_radius, control_sm_radius, margin, margin_xy, tracking,
};

/// The deepest that quotes and lists nest before their content shows as
/// plain text, which keeps parsing and drawing from recursing without
/// bound.
const MAX_NESTING: usize = 16;

/// A block of a Markdown document.
enum Block {
    Heading(u8, Vec<Run>),
    Paragraph(Vec<Run>),
    Code(String),
    Quote(Vec<Block>),
    List {
        /// The first item's number, for a numbered list.
        start: Option<usize>,
        items: Vec<Vec<Block>>,
    },
    Rule,
    /// A table's rows, its header first, each cell's text as runs.
    Table(Vec<Vec<Vec<Run>>>),
}

/// A run of text with one style.
#[derive(Default, Clone)]
struct Run {
    text: String,
    strong: bool,
    emphasis: bool,
    code: bool,
    strike: bool,
    /// Stands for an image without a description, so it draws as the word
    /// Image in the display language.
    unnamed_image: bool,
    /// Where a link goes.
    link: Option<String>,
}

impl Run {
    fn same_style(&self, other: &Self) -> bool {
        self.strong == other.strong
            && self.emphasis == other.emphasis
            && self.code == other.code
            && self.strike == other.strike
            && self.unnamed_image == other.unnamed_image
            && self.link == other.link
    }
}

/// Parses each Markdown text once, and again only after a frame that
/// didn't draw it.
#[derive(Default)]
struct Parser;

impl ComputerMut<&str, Arc<[Block]>> for Parser {
    fn compute(&mut self, markdown: &str) -> Arc<[Block]> {
        parse(markdown).into()
    }
}

type Parsed = FrameCache<Arc<[Block]>, Parser>;

/// Draw `markdown`. Returns where a link that was clicked leads: a web
/// address, or a file as a note's link names it.
pub(crate) fn show(ui: &mut Ui, markdown: &str) -> Option<String> {
    let blocks = ui
        .ctx()
        .memory_mut(|memory| memory.caches.cache::<Parsed>().get(markdown).clone());
    let mut clicked = None;
    ui.scope(|ui| {
        // Each line is as tall as its text, so a list's marker sits on its
        // item's first line and the items stack as closely as paragraphs.
        ui.spacing_mut().interact_size.y = 0.0;
        // The text keeps together however far apart what's around it is.
        ui.spacing_mut().item_spacing.y = SPACE_4;
        draw_blocks(ui, &blocks, &mut clicked);
    });
    clicked
}

fn parse(markdown: &str) -> Vec<Block> {
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, markdown, &options());
    blocks(root, 0)
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.wikilinks_title_after_pipe = true;
    options
}

fn blocks<'a>(node: &'a AstNode<'a>, depth: usize) -> Vec<Block> {
    node.children()
        .flat_map(|child| block(child, depth))
        .collect()
}

fn block<'a>(node: &'a AstNode<'a>, depth: usize) -> Vec<Block> {
    let value = node.data.borrow().value.clone();
    match value {
        NodeValue::Heading(heading) => vec![Block::Heading(heading.level, runs(node))],
        NodeValue::Paragraph => vec![Block::Paragraph(runs(node))],
        NodeValue::CodeBlock(code) => vec![Block::Code(code.literal.trim_end().to_owned())],
        NodeValue::HtmlBlock(html) => vec![Block::Code(html.literal.trim_end().to_owned())],
        NodeValue::ThematicBreak => vec![Block::Rule],
        NodeValue::Table(_) => vec![Block::Table(
            node.children()
                .map(|row| row.children().map(runs).collect())
                .collect(),
        )],
        NodeValue::BlockQuote | NodeValue::MultilineBlockQuote(_) | NodeValue::Alert(_)
            if depth < MAX_NESTING =>
        {
            vec![Block::Quote(blocks(node, depth + 1))]
        }
        NodeValue::List(list) if depth < MAX_NESTING => vec![Block::List {
            start: (list.list_type == ListType::Ordered).then_some(list.start),
            items: node
                .children()
                .map(|item| blocks(item, depth + 1))
                .collect(),
        }],
        _ if node.first_child().is_some() && depth < MAX_NESTING => blocks(node, depth + 1),
        _ => {
            let runs = runs(node);
            if runs.iter().all(|run| run.text.trim().is_empty()) {
                Vec::new()
            } else {
                vec![Block::Paragraph(runs)]
            }
        }
    }
}

/// The styled runs of the content under `node`. A loop walks it, so
/// emphasis nested a hundred thousand deep draws as one run. Blocks under
/// `node`, as in a quote nested deeper than [`MAX_NESTING`], flatten into
/// text.
fn runs<'a>(node: &'a AstNode<'a>) -> Vec<Run> {
    let mut runs = Runs::default();
    for edge in node.traverse() {
        match edge {
            NodeEdge::Start(child) if !std::ptr::eq(child, node) => runs.start(child),
            NodeEdge::End(child) if !std::ptr::eq(child, node) => runs.end(child),
            _ => {}
        }
    }
    runs.runs
}

/// The runs gathered so far, and the styles open where the walk is.
#[derive(Default)]
struct Runs {
    runs: Vec<Run>,
    strong: usize,
    emphasis: usize,
    strike: usize,
    /// The links the walk is inside, innermost last.
    links: Vec<String>,
    /// How many images the walk is inside. Their text gathers in `alt`.
    images: usize,
    alt: String,
}

impl Runs {
    fn start<'a>(&mut self, node: &'a AstNode<'a>) {
        let value = &node.data.borrow().value;
        match value {
            NodeValue::Text(text) => self.push(text, false),
            NodeValue::HtmlInline(text) | NodeValue::Raw(text) => self.push(text, false),
            NodeValue::Code(code) => self.push(&code.literal, true),
            NodeValue::CodeBlock(code) => self.push(code.literal.trim_end(), true),
            NodeValue::HtmlBlock(html) => self.push(html.literal.trim_end(), false),
            NodeValue::SoftBreak => self.push(" ", false),
            NodeValue::LineBreak => self.push("\n", false),
            NodeValue::Strong => self.strong += 1,
            NodeValue::Emph => self.emphasis += 1,
            NodeValue::Strikethrough => self.strike += 1,
            NodeValue::Link(link) => self.links.push(link.url.clone()),
            NodeValue::WikiLink(link) => self.links.push(link.url.clone()),
            NodeValue::Image(_) => self.images += 1,
            _ => {}
        }
    }

    fn end<'a>(&mut self, node: &'a AstNode<'a>) {
        let value = &node.data.borrow().value;
        match value {
            NodeValue::Strong => self.strong = self.strong.saturating_sub(1),
            NodeValue::Emph => self.emphasis = self.emphasis.saturating_sub(1),
            NodeValue::Strikethrough => self.strike = self.strike.saturating_sub(1),
            NodeValue::Link(_) | NodeValue::WikiLink(_) => {
                self.links.pop();
            }
            NodeValue::Image(_) => {
                self.images = self.images.saturating_sub(1);
                if self.images == 0 {
                    // The description, never the image itself.
                    let alt = std::mem::take(&mut self.alt);
                    let unnamed = alt.trim().is_empty();
                    let link = self.links.pop();
                    self.emphasis += 1;
                    if unnamed {
                        self.runs.push(Run {
                            text: "Image".to_owned(),
                            strong: self.strong > 0,
                            emphasis: true,
                            strike: self.strike > 0,
                            unnamed_image: true,
                            link: self.links.last().cloned(),
                            ..Run::default()
                        });
                    } else {
                        self.push(&alt, false);
                    }
                    self.emphasis -= 1;
                    self.links.extend(link);
                }
            }
            // Keeps the words of flattened blocks apart.
            value if value.block() => self.push(" ", false),
            _ => {}
        }
    }

    fn push(&mut self, text: &str, code: bool) {
        if self.images > 0 {
            self.alt.push_str(text);
            return;
        }
        let run = Run {
            text: String::new(),
            strong: self.strong > 0,
            emphasis: self.emphasis > 0,
            code,
            strike: self.strike > 0,
            unnamed_image: false,
            link: self.links.last().cloned(),
        };
        match self.runs.last_mut() {
            Some(last) if last.same_style(&run) => last.text.push_str(text),
            _ => self.runs.push(Run {
                text: text.to_owned(),
                ..run
            }),
        }
    }
}

fn draw_blocks(ui: &mut Ui, blocks: &[Block], clicked: &mut Option<String>) {
    for (index, block) in blocks.iter().enumerate() {
        if index > 0 {
            ui.add_space(SPACE_4);
        }
        draw_block(ui, block, index == 0, clicked);
    }
}

fn draw_block(ui: &mut Ui, block: &Block, first: bool, clicked: &mut Option<String>) {
    let palette = Palette::of(ui.ctx());
    match block {
        Block::Heading(level, runs) => {
            if !first {
                ui.add_space(if *level == 1 { SPACE_12 } else { SPACE_8 });
            }
            let size = match level {
                1 => LARGE_TITLE_SIZE,
                2 => SUBHEADING_SIZE,
                _ => TITLE_SIZE,
            };
            draw_runs(ui, runs, size, true, false, clicked);
        }
        Block::Paragraph(runs) => draw_runs(ui, runs, BODY_SIZE, false, false, clicked),
        Block::Code(code) => {
            Frame::new()
                .fill(palette.muted)
                .stroke(Stroke::new(HAIRLINE, palette.border))
                .corner_radius(control_sm_radius())
                .inner_margin(margin(SPACE_8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::horizontal()
                        .id_salt(ui.next_auto_id())
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let code = Label::new(RichText::new(code).monospace());
                            selection::label(ui, code.wrap_mode(egui::TextWrapMode::Extend));
                        });
                });
        }
        Block::Quote(blocks) => {
            let inner = Frame::new()
                .inner_margin(Margin {
                    left: SPACE_12 as i8,
                    right: SPACE_8 as i8,
                    top: SPACE_4 as i8,
                    bottom: SPACE_4 as i8,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    draw_blocks(ui, blocks, clicked);
                });
            let bar = Rect::from_min_max(
                pos2(inner.response.rect.left(), inner.response.rect.top()),
                pos2(
                    inner.response.rect.left() + 3.0,
                    inner.response.rect.bottom(),
                ),
            );
            ui.painter().rect_filled(
                bar,
                CornerRadius::same(2),
                palette.muted_foreground.gamma_multiply(0.45),
            );
        }
        Block::List { start, items } => {
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    ui.add_space(crate::theme::spacing(ui.ctx()).gap_tight);
                }
                let marker = match start {
                    Some(start) => format!("{}.", start + index),
                    None => "\u{2022}".to_owned(),
                };
                ui.horizontal_top(|ui| {
                    selection::label(ui, Label::new(marker));
                    ui.vertical(|ui| draw_blocks(ui, item, clicked));
                });
            }
        }
        Block::Rule => {
            ui.separator();
        }
        Block::Table(rows) => draw_table(ui, rows, &palette, clicked),
    }
}

/// Trim leading whitespace from the first run and trailing whitespace from
/// the last run of a table cell while preserving inline formatting.
fn trim_cell(cell: &[Run]) -> Vec<Run> {
    let mut trimmed: Vec<Run> = cell.to_vec();
    while let Some(first) = trimmed.first_mut() {
        let stripped = first.text.trim_start();
        if stripped.is_empty() {
            trimmed.remove(0);
        } else {
            first.text = stripped.to_owned();
            break;
        }
    }
    while let Some(last) = trimmed.last_mut() {
        let stripped = last.text.trim_end();
        if stripped.is_empty() {
            trimmed.pop();
        } else {
            last.text = stripped.to_owned();
            break;
        }
    }
    trimmed
}

/// A table in a rounded card with a tinted header row, hairline row dividers,
/// and inline formatting preserved inside each cell. A table wider than the
/// available room scrolls sideways.
fn draw_table(
    ui: &mut Ui,
    rows: &[Vec<Vec<Run>>],
    palette: &Palette,
    clicked: &mut Option<String>,
) {
    Frame::new()
        .fill(palette.surface)
        .stroke(Stroke::new(HAIRLINE, palette.border))
        .corner_radius(card_radius())
        .inner_margin(margin_xy(SPACE_12, SPACE_8))
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt(ui.next_auto_id())
                .auto_shrink([true, true])
                .show(ui, |ui| {
                    let header_bg = ui.painter().add(Shape::Noop);
                    let mut row_bounds = Vec::with_capacity(rows.len());
                    let grid = egui::Grid::new(ui.next_auto_id())
                        .spacing(egui::vec2(SPACE_24, SPACE_8))
                        .show(ui, |ui| {
                            for (index, row) in rows.iter().enumerate() {
                                let top = ui.cursor().top();
                                for cell in row {
                                    let runs = trim_cell(cell);
                                    draw_runs(ui, &runs, BODY_SIZE, index == 0, true, clicked);
                                }
                                ui.end_row();
                                row_bounds.push((top, ui.cursor().top()));
                            }
                        });
                    let x_range = grid.response.rect.x_range().expand(SPACE_4);
                    if let Some(&(top, bottom)) = row_bounds.first() {
                        let header_rect = Rect::from_min_max(
                            pos2(
                                x_range.min,
                                (top - SPACE_4).max(grid.response.rect.top() - SPACE_4),
                            ),
                            pos2(x_range.max, bottom - SPACE_4),
                        );
                        ui.painter().set(
                            header_bg,
                            Shape::rect_filled(header_rect, control_sm_radius(), palette.muted),
                        );
                    }
                    for &(_, bottom) in row_bounds.iter().take(row_bounds.len().saturating_sub(1)) {
                        ui.painter().hline(
                            x_range,
                            bottom - SPACE_4,
                            Stroke::new(HAIRLINE, palette.border),
                        );
                    }
                });
        });
}

fn draw_runs(
    ui: &mut Ui,
    runs: &[Run],
    size: f32,
    heading: bool,
    single_line: bool,
    clicked: &mut Option<String>,
) {
    let palette = Palette::of(ui.ctx());
    let draw = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for run in runs {
            let shown = if run.unnamed_image {
                crate::common::lang(ui.ctx()).pick("Image", "Image", "Imagen")
            } else {
                run.text.as_str()
            };
            let mut text = RichText::new(shown).size(size);
            if (run.strong || heading) && !run.code {
                // Bold reads as the semibold weight, where the font has one.
                text = text.font(crate::theme::font(
                    ui.ctx(),
                    size,
                    crate::theme::Weight::Semibold,
                ));
            }
            if heading && !run.code {
                text = text.extra_letter_spacing(tracking(size));
            }
            if run.emphasis {
                // The drawn italic, where the font has one at this weight;
                // bold italic slants the semibold.
                let (italic, drawn) = crate::theme::italic_font(ui.ctx(), size);
                if drawn && !run.strong && !heading && !run.code {
                    text = text.font(italic);
                } else {
                    text = text.italics();
                }
            }
            if run.code {
                text = text.monospace().background_color(palette.muted);
            }
            if run.strike {
                text = text.strikethrough();
            }
            match &run.link {
                Some(url) => {
                    let mut link = selection::link(ui, text);
                    // What the text says already needs no saying again.
                    if *url != run.text {
                        link = link.on_hover_text(url);
                    }
                    if link.clicked() {
                        *clicked = Some(url.clone());
                    }
                }
                None => {
                    selection::label(ui, Label::new(text));
                }
            }
        }
    };
    if single_line {
        // From the top of the table's row: `horizontal` would center the
        // text in the height of a button, which the row doesn't have.
        ui.bounded_scope(
            UiBuilder::new().layout(Layout::left_to_right(Align::Min)),
            draw,
        );
    } else {
        ui.horizontal_wrapped(draw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How deep the test documents nest, far deeper than anyone writes by
    /// hand.
    const DEEP: usize = 100_000;

    fn emphasis() -> String {
        format!("{}deep{}", "*".repeat(DEEP), "*".repeat(DEEP))
    }

    fn quotes() -> String {
        format!("{} deep quote\n", ">".repeat(DEEP))
    }

    fn lists() -> String {
        format!("{}deep list\n", "- ".repeat(DEEP))
    }

    fn mixed() -> String {
        format!(
            "{}*[link **deep** ![alt *text*](https://example.com/a.png)](https://example.com)*\n",
            "> - 1. ".repeat(DEEP / 10)
        )
    }

    /// Every run's text in `blocks`, in order.
    fn text(blocks: &[Block]) -> String {
        let mut text = String::new();
        let mut stack: Vec<&Block> = blocks.iter().rev().collect();
        while let Some(block) = stack.pop() {
            match block {
                Block::Heading(_, runs) | Block::Paragraph(runs) => {
                    text.extend(runs.iter().map(|run| run.text.as_str()));
                }
                Block::Code(code) => text.push_str(code),
                Block::Quote(blocks) => stack.extend(blocks.iter().rev()),
                Block::List { items, .. } => {
                    stack.extend(items.iter().rev().flat_map(|item| item.iter().rev()));
                }
                Block::Rule => {}
                Block::Table(rows) => {
                    for cell in rows.iter().flatten() {
                        text.extend(cell.iter().map(|run| run.text.as_str()));
                    }
                }
            }
        }
        text
    }

    #[test]
    fn deeply_nested_markdown_parses_and_draws_on_a_one_megabyte_stack() {
        // A Windows main thread, where Noura draws, has 1 MB of stack.
        let drawn = std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(|| {
                let context = egui::Context::default();
                let mut texts = Vec::new();
                for markdown in [emphasis(), quotes(), lists(), mixed()] {
                    texts.push(text(&parse(&markdown)));
                    for _ in 0..2 {
                        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
                            show(ui, &markdown);
                        });
                        output.textures_delta.clear();
                    }
                }
                texts
            })
            .expect("the drawing thread starts")
            .join()
            .expect("deep Markdown draws without a panic");
        assert!(drawn[0].contains("deep"), "{:?}", drawn[0]);
        assert!(drawn[1].contains("deep quote"), "{:?}", drawn[1]);
        assert!(drawn[2].contains("deep list"), "{:?}", drawn[2]);
        assert!(drawn[3].contains("link deep alt text"), "{:?}", drawn[3]);
    }

    #[test]
    fn a_table_parses_into_rows_of_cells_with_its_header_first() {
        let blocks = parse("| Plant | Pot |\n|---|---|\n| Thyme | 15 cm |\n");
        let [Block::Table(rows)] = blocks.as_slice() else {
            panic!("one table");
        };
        let cells: Vec<Vec<String>> = rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| cell.iter().map(|run| run.text.as_str()).collect())
                    .collect()
            })
            .collect();
        assert_eq!(cells, [["Plant", "Pot"], ["Thyme", "15 cm"]]);
    }

    #[test]
    fn a_link_to_a_file_shows_its_name_or_its_own_words() {
        let blocks =
            parse("I made [[Packing List]] and [[Notes/Soup|the *soup*]], `[[not this]]`.");
        let [Block::Paragraph(runs)] = blocks.as_slice() else {
            panic!("one paragraph");
        };
        let links: Vec<(&str, &str)> = runs
            .iter()
            .filter_map(|run| Some((run.text.as_str(), run.link.as_deref()?)))
            .collect();
        assert_eq!(
            links,
            [
                ("Packing List", "Packing List"),
                ("the *soup*", "Notes/Soup")
            ]
        );
        assert!(
            runs.iter()
                .any(|run| run.code && run.text == "[[not this]]")
        );
    }

    #[test]
    fn nested_emphasis_draws_as_one_styled_run() {
        let blocks = parse(&format!("{}deep{}", "*".repeat(31), "*".repeat(31)));
        let [Block::Paragraph(runs)] = blocks.as_slice() else {
            panic!("one paragraph");
        };
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].text, "deep");
        assert!(runs[0].strong && runs[0].emphasis);
    }

    #[test]
    fn an_image_shows_its_description_outside_its_link() {
        let blocks =
            parse("[see ![a *ripe* tomato](https://example.com/t.png)](https://example.com)");
        let [Block::Paragraph(runs)] = blocks.as_slice() else {
            panic!("one paragraph");
        };
        let shown: Vec<(&str, Option<&str>, bool)> = runs
            .iter()
            .map(|run| (run.text.as_str(), run.link.as_deref(), run.emphasis))
            .collect();
        assert_eq!(
            shown,
            [
                ("see ", Some("https://example.com"), false),
                ("a ripe tomato", None, true),
            ]
        );
    }

    /// The room between one line and the next in `markdown`, where what's
    /// around it stands `around` points apart.
    fn gaps(markdown: &'static str, around: f32) -> Vec<f32> {
        use egui_kittest::kittest::Queryable;

        let mut themed = false;
        let mut harness = egui_kittest::Harness::new_ui(move |ui| {
            if !themed {
                crate::theme::install(ui.ctx());
                themed = true;
            }
            ui.spacing_mut().item_spacing.y = around;
            show(ui, markdown);
            ui.label("After");
        });
        harness.run();
        let mut lines: Vec<Rect> = harness
            .query_all_by_role(egui::accesskit::Role::Label)
            .map(|label| label.rect())
            .collect();
        lines.sort_by(|one, other| one.top().total_cmp(&other.top()));
        // A list's marker and its text are on one line.
        lines.dedup_by(|next, line| next.top() == line.top());
        lines
            .windows(2)
            .map(|pair| pair[1].top() - pair[0].bottom())
            .collect()
    }

    #[test]
    fn a_list_stays_together_wherever_it_shows() {
        let markdown = "Sources\n\n- One\n- Two\n- Three\n";
        assert_eq!(gaps(markdown, 4.0), [8.0, 6.0, 6.0, 4.0]);
        // What follows keeps the distance of what's around the text.
        assert_eq!(gaps(markdown, 16.0), [8.0, 6.0, 6.0, 16.0]);
    }

    /// The header's tint and the lines between rows go by where the rows
    /// are, so the text has to be there too.
    #[test]
    fn a_tables_text_starts_at_the_top_of_its_row() {
        use egui_kittest::kittest::Queryable;

        let table = "| Plant | Pot |\n|---|---|\n| Thyme | 15 cm |\n";
        let mut themed = false;
        let mut harness = egui_kittest::Harness::new_ui(move |ui| {
            if !themed {
                crate::theme::install(ui.ctx());
                themed = true;
            }
            ui.label("Above");
            ui.spacing_mut().item_spacing.y = 0.0;
            show(ui, table);
        });
        harness.run();
        let bottom = |label| harness.get_by_label(label).rect().bottom();
        let top = |label| harness.get_by_label(label).rect().top();
        let row = bottom("Plant") - top("Plant") + SPACE_8;
        assert!((top("Thyme") - top("Plant") - row).abs() < 1.0);
        let gap = top("Plant") - bottom("Above");
        assert!(gap < 2.0 * SPACE_8 + 2.0, "{gap}");
    }
}
