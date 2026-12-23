//! The `[[links]]` in text you edit in place, such as a task's
//! description. At rest a link shows its label or its target, underlined,
//! and a click opens it as it does in a note. While you edit, the text
//! shows every character it holds, and Cmd-click or Ctrl-click opens a
//! link. A link that leads to no file has the color broken links have in
//! a note, and following it offers to create the note.
//!
//! The text keeps every character in both: the brackets at rest are only
//! too small to see, so a click puts the caret where it lands.

use std::ops::Range;
use std::sync::Arc;

use app_core::{App, NoteLinks, OpenAs, body_links};
use egui::{
    Color32, CursorIcon, FontId, Galley, Pos2, Rect, Response, Sense, Stroke, TextFormat, Ui,
    WidgetInfo,
    accesskit::Role,
    pos2,
    text::{ByteIndex, LayoutJob, LayoutSection},
};

use crate::theme::{BODY_SIZE, HAIRLINE, Palette};

/// The size of the characters a link hides at rest.
const HIDDEN: f32 = 0.01;

/// A link in the text, in bytes.
struct TextLink {
    whole: Range<usize>,
    /// What shows of it at rest: its label, or its target and heading.
    shown: Range<usize>,
    /// What stands between the brackets, up to the label.
    target: Range<usize>,
    /// Whether it leads to a file.
    found: bool,
}

/// The links in one text, ready to lay out and to click.
pub(super) struct TextLinks {
    /// The text the links are in, and the only one their bytes fit.
    text: String,
    links: Vec<TextLink>,
    files: Option<NoteLinks>,
    editing: bool,
}

/// A link that was clicked, and how to open it.
pub(super) struct Followed {
    pub(super) target: String,
    pub(super) how: OpenAs,
}

impl TextLinks {
    /// The links in `text`, led where `files` says, shown whole while you
    /// are `editing`.
    pub(super) fn new(text: &str, files: Option<NoteLinks>, editing: bool) -> Self {
        let links = links_in(text, files.as_ref());
        Self {
            text: text.to_owned(),
            links,
            files,
            editing,
        }
    }

    /// `text` laid out at the body's size and `width`, with its links. The
    /// field lays out again what a keystroke, a paste or an undo made of
    /// its text, so links in another text than these are read again.
    pub(super) fn layout(&self, ui: &Ui, text: &str, width: f32) -> Arc<Galley> {
        let palette = Palette::of(ui.ctx());
        let color = ui
            .visuals()
            .override_text_color
            .unwrap_or_else(|| ui.visuals().widgets.inactive.text_color());
        let font = FontId::proportional(BODY_SIZE);
        let plain = TextFormat::simple(font.clone(), color);
        let hidden = TextFormat::simple(FontId::proportional(HIDDEN), Color32::TRANSPARENT);
        let mut job = LayoutJob {
            text: text.to_owned(),
            ..LayoutJob::default()
        };
        job.wrap.max_width = width;
        let read;
        let links = if text == self.text {
            &self.links
        } else {
            read = links_in(text, self.files.as_ref());
            &read
        };
        let mut end = 0;
        let mut push = |to: usize, format: &TextFormat| {
            if to > end {
                job.sections.push(LayoutSection {
                    leading_space: 0.0,
                    byte_range: ByteIndex(end)..ByteIndex(to),
                    format: format.clone(),
                });
                end = to;
            }
        };
        for link in links {
            let color = if link.found {
                ui.visuals().hyperlink_color
            } else {
                palette.destructive
            };
            let mut drawn = TextFormat::simple(font.clone(), color);
            push(link.whole.start, &plain);
            if self.editing {
                push(link.whole.end, &drawn);
            } else {
                drawn.underline = Stroke::new(HAIRLINE, color);
                push(link.shown.start, &hidden);
                push(link.shown.end, &drawn);
                push(link.whole.end, &hidden);
            }
        }
        push(text.len(), &plain);
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    }

    /// Take clicks on the links of `text`, which the field `field` drew as
    /// `galley` at `at`. Returns the one clicked. Text that changed since
    /// its links were read takes clicks on the next frame.
    pub(super) fn interact(
        &self,
        ui: &Ui,
        field: &Response,
        text: &str,
        (galley, at): (&Galley, Pos2),
        missing: &str,
    ) -> Option<Followed> {
        if text != self.text {
            return None;
        }
        // A plain click in text you're editing places the caret.
        let clickable = !self.editing || ui.input(|input| input.modifiers.command);
        let mut followed = None;
        for (index, link) in self.links.iter().enumerate() {
            let shown = if self.editing {
                &link.whole
            } else {
                &link.shown
            };
            for (row, rect) in rects(galley, text, shown).into_iter().enumerate() {
                // The first line's part stands for the link to the keyboard
                // and to a screen reader.
                // The field takes a drag that starts on a link, and with
                // it the keyboard, unless the link senses drags too.
                let mut sense = if clickable {
                    Sense::CLICK | Sense::DRAG
                } else {
                    Sense::hover()
                };
                if row == 0 {
                    sense |= Sense::FOCUSABLE;
                }
                let part = ui.interact(
                    rect.translate(at.to_vec2()).intersect(field.rect),
                    field.id.with(("link", index, row)),
                    sense,
                );
                if row == 0 {
                    part.widget_info(|| {
                        WidgetInfo::labeled(Role::Link, true, &text[link.shown.clone()])
                    });
                    if part.has_focus() && crate::common::focus_visible(ui.ctx()) {
                        crate::common::focus_ring(
                            ui.painter(),
                            part.rect,
                            crate::theme::control_sm_radius(),
                            &Palette::of(ui.ctx()),
                        );
                    }
                }
                let part = if clickable {
                    part.on_hover_cursor(CursorIcon::PointingHand)
                } else {
                    part
                };
                let part = if link.found {
                    part
                } else {
                    part.on_hover_text(missing)
                };
                if part.clicked() || part.middle_clicked() {
                    let kept = part.middle_clicked() || ui.input(|input| input.modifiers.command);
                    followed = Some(Followed {
                        target: text[link.target.clone()].to_owned(),
                        how: if kept { OpenAs::Kept } else { OpenAs::Preview },
                    });
                }
            }
        }
        followed
    }
}

/// The links in `text`, led where `files` says.
fn links_in(text: &str, files: Option<&NoteLinks>) -> Vec<TextLink> {
    body_links(text)
        .into_iter()
        .map(|link| {
            let end = link.fragment.as_ref().map_or(link.target.end, |it| it.end);
            let target = link.target.start..end;
            TextLink {
                found: files.is_some_and(|files| files.leads_somewhere(&text[target.clone()])),
                shown: link.label.unwrap_or_else(|| target.clone()),
                whole: link.whole,
                target,
            }
        })
        .collect()
}

/// Where the bytes `range` of `text` stand in `galley`, a rectangle for
/// each line they're on.
fn rects(galley: &Galley, text: &str, range: &Range<usize>) -> Vec<Rect> {
    let start = text[..range.start].chars().count();
    let end = start + text[range.clone()].chars().count();
    let mut rects = Vec::new();
    let mut first = 0;
    for row in &galley.rows {
        let count = row.glyphs.len();
        let from = start.max(first);
        let to = end.min(first + count);
        if from < to {
            let left = row.pos.x + row.glyphs[from - first].pos.x;
            let right = row.pos.x + row.glyphs[to - first - 1].max_x();
            let line = row.rect();
            rects.push(Rect::from_min_max(
                pos2(left, line.top()),
                pos2(right, line.bottom()),
            ));
        }
        first += row.char_count_including_newline().0;
    }
    rects
}

/// Open the link `followed` in the text the plugin draws in `node`, or
/// return the web address you should see first.
pub(super) fn follow(
    app: &mut App,
    place: &app_core::PluginPlace,
    node: &str,
    followed: &Followed,
) -> Option<String> {
    app.follow_plugin_link(place, node, &followed.target, followed.how)
}
