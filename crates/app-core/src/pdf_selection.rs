//! Selecting the text of a PDF's pages: which character a point on a page
//! is nearest, the word or line around it, and the text and rectangles of
//! a selection that runs from one place in the pages to another. It works
//! on the lines the PDF's text device collects for search, each character
//! with its box on the page, and reads them in the order the PDF draws
//! them.

use crate::pdf::Line;

/// A place between two characters of a PDF's text: the page, from 1, the
/// line on that page, and how many of the line's characters come before
/// it. Carets order as the text reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Caret {
    pub(crate) page: usize,
    pub(crate) line: usize,
    pub(crate) char: usize,
}

impl Caret {
    /// Before the first character of the page `page`.
    pub(crate) fn start_of(page: usize) -> Self {
        Self {
            page,
            line: 0,
            char: 0,
        }
    }

    /// After the last character of the page `page`, whatever its text.
    pub(crate) fn end_of(page: usize) -> Self {
        Self {
            page,
            line: usize::MAX,
            char: usize::MAX,
        }
    }
}

/// How far a press reaches as you drag: a character at a time, or whole
/// words after a double-click, or whole lines after a triple-click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    Char,
    Word,
    Line,
}

impl Unit {
    /// The unit `clicks` clicks in a row select by.
    pub(crate) fn of_clicks(clicks: u8) -> Self {
        match clicks {
            0 | 1 => Self::Char,
            2 => Self::Word,
            _ => Self::Line,
        }
    }
}

/// What a point on a page hits: the line nearest it, the caret nearest it
/// on that line, and the character under it or nearest it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hit {
    pub(crate) line: usize,
    pub(crate) caret: usize,
    pub(crate) under: usize,
}

/// How many characters of `line` have a box: all of them, as the text
/// device collects them.
fn length(line: &Line) -> usize {
    line.text.chars().count().min(line.boxes.len())
}

fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn center([left, top, right, bottom]: [f32; 4]) -> [f32; 2] {
    [(left + right) / 2.0, (top + bottom) / 2.0]
}

/// The nearest and farthest `edges` reach along `axis`.
fn reach([left, top, right, bottom]: [f32; 4], axis: [f32; 2]) -> (f32, f32) {
    let corners = [[left, top], [right, top], [left, bottom], [right, bottom]];
    corners
        .iter()
        .map(|corner| dot(*corner, axis))
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
            (low.min(at), high.max(at))
        })
}

/// The way `line` reads, as a unit vector, and the way the lines after it
/// lie, a quarter turn clockwise from it on the page: right and down for
/// upright text, down and left for text a page turned a quarter carries.
fn axes(line: &Line, count: usize) -> ([f32; 2], [f32; 2]) {
    let first = center(line.boxes[0]);
    let last = center(line.boxes[count - 1]);
    let run = [last[0] - first[0], last[1] - first[1]];
    let length = run[0].hypot(run[1]);
    let along = if length > 1e-3 {
        [run[0] / length, run[1] / length]
    } else {
        [1.0, 0.0]
    };
    (along, [-along[1], along[0]])
}

/// How far `line` reaches along `axis`.
fn span(line: &Line, count: usize, axis: [f32; 2]) -> (f32, f32) {
    line.boxes[..count]
        .iter()
        .map(|edges| reach(*edges, axis))
        .fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(low, high), (from, to)| (low.min(from), high.max(to)),
        )
}

/// How far `at` lies outside the range `low` to `high`.
fn outside(at: f32, (low, high): (f32, f32)) -> f32 {
    (low - at).max(at - high).max(0.0)
}

/// What the point `at`, in the page's own points from its top-left
/// corner, hits in the page's text `lines`: the line nearest it across
/// the way the lines read, then along it, and on that line the caret
/// between the two characters whose middles it falls between. A point
/// past the last line hits the end of the text, and one before the first
/// line its start. `None` for a page without text.
pub(crate) fn hit(lines: &[Line], at: [f32; 2]) -> Option<Hit> {
    let mut nearest: Option<(f32, f32, usize)> = None;
    for (index, line) in lines.iter().enumerate() {
        let count = length(line);
        if count == 0 {
            continue;
        }
        let (along, across) = axes(line, count);
        let distance = (
            outside(dot(at, across), span(line, count, across)),
            outside(dot(at, along), span(line, count, along)),
        );
        let closer = nearest.is_none_or(|(across, along, _)| {
            distance.0 < across - 0.01 || (distance.0 <= across + 0.01 && distance.1 < along)
        });
        if closer {
            nearest = Some((distance.0, distance.1, index));
        }
    }
    let (_, _, index) = nearest?;
    let line = &lines[index];
    let count = length(line);
    let (along, across) = axes(line, count);
    let (before, after) = span(line, count, across);
    let first = lines.iter().position(|line| length(line) > 0);
    let last = lines.iter().rposition(|line| length(line) > 0);
    let across_at = dot(at, across);
    if Some(index) == last && across_at > after {
        return Some(Hit {
            line: index,
            caret: count,
            under: count - 1,
        });
    }
    if Some(index) == first && across_at < before {
        return Some(Hit {
            line: index,
            caret: 0,
            under: 0,
        });
    }
    let along_at = dot(at, along);
    let boxes = &line.boxes[..count];
    let caret = boxes
        .iter()
        .position(|edges| dot(center(*edges), along) > along_at)
        .unwrap_or(count);
    let under = boxes
        .iter()
        .position(|edges| reach(*edges, along).1 > along_at)
        .unwrap_or(count)
        .min(count - 1);
    Some(Hit {
        line: index,
        caret,
        under,
    })
}

/// What kind of character `ch` is, for double-click: space, part of a
/// word, or punctuation and symbols.
fn kind(ch: char) -> u8 {
    if ch.is_whitespace() {
        0
    } else if ch.is_alphanumeric() || ch == '_' {
        1
    } else {
        2
    }
}

/// The range of characters `unit` selects around `hit` on its line of
/// `lines`, on the page `page`: no characters for [`Unit::Char`], the run
/// of word characters, spaces or punctuation under the point for
/// [`Unit::Word`], and the whole line for [`Unit::Line`].
pub(crate) fn around(lines: &[Line], page: usize, hit: Hit, unit: Unit) -> (Caret, Caret) {
    let caret = |char| Caret {
        page,
        line: hit.line,
        char,
    };
    let Some(line) = lines.get(hit.line) else {
        return (caret(hit.caret), caret(hit.caret));
    };
    let count = length(line);
    match unit {
        Unit::Char => (caret(hit.caret), caret(hit.caret)),
        Unit::Line => (caret(0), caret(count)),
        Unit::Word => {
            let chars: Vec<char> = line.text.chars().take(count).collect();
            let Some(&under) = chars.get(hit.under) else {
                return (caret(hit.caret), caret(hit.caret));
            };
            let wanted = kind(under);
            let mut start = hit.under;
            while start > 0 && kind(chars[start - 1]) == wanted {
                start -= 1;
            }
            let mut end = hit.under + 1;
            while end < count && kind(chars[end]) == wanted {
                end += 1;
            }
            (caret(start), caret(end))
        }
    }
}

/// The parts of the lines of `lines`, the text of the page `page`, that
/// lie between `start` and `end`: each line's index and the range of its
/// characters, in reading order. A line the selection covers none of
/// gives an empty range.
fn parts(
    lines: &[Line],
    page: usize,
    start: Caret,
    end: Caret,
) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
    let within = (start.page..=end.page).contains(&page) && !lines.is_empty();
    let first = if page == start.page { start.line } else { 0 };
    let last = if page == end.page {
        end.line.min(lines.len().saturating_sub(1))
    } else {
        lines.len().saturating_sub(1)
    };
    let range = if within { first..last + 1 } else { 0..0 };
    range.filter_map(move |index| {
        let count = length(lines.get(index)?);
        let from = if page == start.page && index == start.line {
            start.char.min(count)
        } else {
            0
        };
        let to = if page == end.page && index == end.line {
            end.char.min(count)
        } else {
            count
        };
        Some((index, from, to.max(from)))
    })
}

/// The rectangles that cover the text of the page `page`, whose lines are
/// `lines`, between `start` and `end`: one for each line, as left, top,
/// width and height in the page's own points.
pub(crate) fn rects(lines: &[Line], page: usize, start: Caret, end: Caret) -> Vec<[f32; 4]> {
    parts(lines, page, start, end)
        .filter(|(_, from, to)| from < to)
        .map(|(index, from, to)| {
            let [left, top, right, bottom] = lines[index].boxes[from..to].iter().fold(
                [
                    f32::INFINITY,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                ],
                |edges, side| {
                    [
                        edges[0].min(side[0]),
                        edges[1].min(side[1]),
                        edges[2].max(side[2]),
                        edges[3].max(side[3]),
                    ]
                },
            );
            [left, top, right - left, bottom - top]
        })
        .collect()
}

/// The text of the page `page`, whose lines are `lines`, between `start`
/// and `end`: one piece for each line with selected characters.
pub(crate) fn pieces(lines: &[Line], page: usize, start: Caret, end: Caret) -> Vec<String> {
    parts(lines, page, start, end)
        .filter(|(_, from, to)| from < to)
        .map(|(index, from, to)| {
            lines[index]
                .text
                .chars()
                .skip(from)
                .take(to - from)
                .collect()
        })
        .collect()
}

/// Whether the point `at`, in the page's own points, lies over a line of
/// `lines`.
pub(crate) fn over_text(lines: &[Line], at: [f32; 2]) -> bool {
    lines.iter().any(|line| {
        let count = length(line);
        count > 0
            && line.boxes[..count]
                .iter()
                .any(|[left, top, right, bottom]| {
                    (*left..=*right).contains(&at[0]) && (*top..=*bottom).contains(&at[1])
                })
    })
}

#[cfg(test)]
mod tests {
    use super::{Caret, Hit, Unit, around, hit, over_text, pieces, rects};
    use crate::pdf::Line;

    /// A line of `text` whose characters sit 10 points wide each from 20
    /// points in, 12 points tall from `top` down.
    fn line(text: &str, top: f32) -> Line {
        Line {
            text: text.to_owned(),
            top,
            boxes: (0..text.chars().count())
                .map(|index| {
                    let left = 20.0 + 10.0 * index as f32;
                    [left, top, left + 10.0, top + 12.0]
                })
                .collect(),
        }
    }

    fn caret(page: usize, line: usize, char: usize) -> Caret {
        Caret { page, line, char }
    }

    #[test]
    fn a_point_hits_the_caret_between_the_middles_it_falls_between() {
        let lines = [line("An apple", 60.0), line("a day.", 80.0)];
        // The middle of "A" is 25 points in: left of it is the line's
        // start, right of it the caret after "A".
        assert_eq!(
            hit(&lines, [24.0, 66.0]),
            Some(Hit {
                line: 0,
                caret: 0,
                under: 0
            })
        );
        assert_eq!(
            hit(&lines, [26.0, 66.0]),
            Some(Hit {
                line: 0,
                caret: 1,
                under: 0
            })
        );
        // Past the end of a line, the caret after its last character.
        assert_eq!(hit(&lines, [500.0, 82.0]).map(|hit| hit.caret), Some(6));
        // Left of a line, its start.
        assert_eq!(
            hit(&lines, [0.0, 82.0]).map(|hit| (hit.line, hit.caret)),
            Some((1, 0))
        );
        // Between two lines, the nearer.
        assert_eq!(hit(&lines, [40.0, 74.0]).map(|hit| hit.line), Some(0));
        assert_eq!(hit(&lines, [40.0, 77.0]).map(|hit| hit.line), Some(1));
        // Below the last line, the end of the text; above the first, its
        // start.
        assert_eq!(
            hit(&lines, [20.0, 400.0]).map(|hit| (hit.line, hit.caret)),
            Some((1, 6))
        );
        assert_eq!(
            hit(&lines, [300.0, 0.0]).map(|hit| (hit.line, hit.caret)),
            Some((0, 0))
        );
        assert_eq!(hit(&[], [0.0, 0.0]), None);
        let blank = [Line::default()];
        assert_eq!(hit(&blank, [0.0, 0.0]), None);
    }

    #[test]
    fn text_a_quarter_turn_reads_down_the_page() {
        // Characters run down from 100 points, 10 tall each, and the
        // next line lies left of the first.
        let turned = |text: &str, left: f32| Line {
            text: text.to_owned(),
            top: 100.0,
            boxes: (0..text.chars().count())
                .map(|index| {
                    let top = 100.0 + 10.0 * index as f32;
                    [left, top, left + 12.0, top + 10.0]
                })
                .collect(),
        };
        let lines = [turned("abc", 200.0), turned("def", 180.0)];
        assert_eq!(
            hit(&lines, [205.0, 116.0]).map(|hit| (hit.line, hit.caret)),
            Some((0, 2))
        );
        assert_eq!(
            hit(&lines, [185.0, 104.0]).map(|hit| (hit.line, hit.caret)),
            Some((1, 0))
        );
        // Left of the last line lies past the text.
        assert_eq!(
            hit(&lines, [100.0, 104.0]).map(|hit| (hit.line, hit.caret)),
            Some((1, 3))
        );
    }

    #[test]
    fn a_double_click_takes_the_word_and_a_triple_click_the_line() {
        let lines = [line("Apple and apple.", 60.0)];
        let on = |x: f32| hit(&lines, [x, 66.0]).unwrap();
        // "and" is characters 6 to 9, from 80 points in.
        assert_eq!(
            around(&lines, 2, on(92.0), Unit::Word),
            (caret(2, 0, 6), caret(2, 0, 9))
        );
        // The full stop is a word of its own.
        assert_eq!(
            around(&lines, 2, on(175.0), Unit::Word),
            (caret(2, 0, 15), caret(2, 0, 16))
        );
        assert_eq!(
            around(&lines, 2, on(92.0), Unit::Line),
            (caret(2, 0, 0), caret(2, 0, 16))
        );
        assert_eq!(
            around(&lines, 2, on(92.0), Unit::Char),
            (caret(2, 0, 7), caret(2, 0, 7))
        );
    }

    #[test]
    fn a_selection_covers_each_line_it_runs_across_and_reads_line_by_line() {
        let lines = [line("First page.", 60.0), line("An apple a day.", 80.0)];
        let start = caret(1, 0, 6);
        let end = caret(1, 1, 2);
        assert_eq!(
            rects(&lines, 1, start, end),
            [[80.0, 60.0, 50.0, 12.0], [20.0, 80.0, 20.0, 12.0]]
        );
        assert_eq!(pieces(&lines, 1, start, end), ["page.", "An"]);
        // From the end of a line, only the next line's characters.
        assert_eq!(pieces(&lines, 1, caret(1, 0, 11), caret(1, 1, 2)), ["An"]);
        // A page the selection runs through whole.
        assert_eq!(
            pieces(&lines, 2, caret(1, 0, 3), caret(3, 0, 1)),
            ["First page.", "An apple a day."]
        );
        assert_eq!(
            pieces(&lines, 3, Caret::start_of(3), Caret::end_of(3)),
            ["First page.", "An apple a day."]
        );
        assert!(pieces(&lines, 4, caret(1, 0, 0), caret(3, 0, 0)).is_empty());
        assert!(rects(&[], 1, Caret::start_of(1), Caret::end_of(1)).is_empty());
    }

    #[test]
    fn several_characters_from_one_glyph_and_wide_characters_select_one_by_one() {
        // "ﬁ" drawn as "fi", each half of the glyph's box, and "é" and
        // "→", which UTF-8 writes in two and three bytes.
        let lines = [Line {
            text: "fié→".to_owned(),
            top: 0.0,
            boxes: vec![
                [0.0, 0.0, 5.0, 10.0],
                [5.0, 0.0, 10.0, 10.0],
                [10.0, 0.0, 20.0, 10.0],
                [20.0, 0.0, 30.0, 10.0],
            ],
        }];
        let at = hit(&lines, [6.0, 5.0]).unwrap();
        assert_eq!(at.caret, 1);
        assert_eq!(pieces(&lines, 1, caret(1, 0, 1), caret(1, 0, 4)), ["ié→"]);
        assert!(over_text(&lines, [25.0, 5.0]));
        assert!(!over_text(&lines, [35.0, 5.0]));
    }
}
