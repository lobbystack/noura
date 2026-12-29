//! Selecting a PDF's text in its tab: a press and a drag select by
//! character across lines and pages, a double-click a word and a
//! triple-click a line, Shift moves the end, Select All takes every page,
//! and Copy hands the text to the clipboard. The pages' text comes from
//! the PDF's thread, so a press on a page whose text isn't read yet takes
//! effect once it is.

use crate::{pdf_viewer::pdf, support};
use std::time::{Duration, Instant};

use app_core::{App, PdfState, PdfView, TabId};
use support::{Call, FakeSystem, Fixture, open_from_tree, wait_until};

/// A PDF of `pages`, each the content stream that draws it, the angle the
/// page turns clockwise, and its size in points. Text draws in Helvetica
/// with the Windows encoding, so `\xe9` reads as "é".
pub fn pdf_of(pages: &[(&[u8], u32, [u32; 2])]) -> Vec<u8> {
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            (0..pages.len())
                .map(|index| format!("{} 0 R", 5 + 2 * index))
                .collect::<Vec<_>>()
                .join(" "),
            pages.len()
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ];
    for (index, (content, rotate, [width, height])) in pages.iter().enumerate() {
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend_from_slice(content);
        stream.extend_from_slice(b"\nendstream");
        objects.push(stream);
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Rotate {rotate} \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                4 + 2 * index
            )
            .into_bytes(),
        );
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", index + 1).bytes());
        out.extend_from_slice(body);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );
    out
}

const LETTER: [u32; 2] = [612, 792];

/// Open the PDF at `path` from the tree, wait until it shows, and lay it
/// out at its own size in a tab 700 points wide.
fn open(app: &mut App, path: &str) -> TabId {
    let tab = open_from_tree(app, path);
    wait_until(app, "the PDF opens", |app| {
        app.pdf(tab).map(|pdf| pdf.state().clone()) == Some(PdfState::Ready)
    });
    app.size_pdf(tab, 700.0, 1.0, 1.0);
    app.pdf_actual_size(tab);
    tab
}

/// Show `height` points of the pages from the top, after the jump the tab
/// asks for, if any, which asks for the text of the pages that show.
fn show(app: &mut App, tab: TabId, height: f32) {
    let pdf = view(app, tab);
    let jump = pdf.jump();
    let width = pdf.content_size()[0];
    app.show_pdf_area(
        tab,
        app_core::PdfArea {
            left: 0.0,
            top: jump.map_or(0.0, |jump| jump.top),
            width,
            height,
            jump: jump.map_or(0, |jump| jump.seq),
        },
    );
}

fn view(app: &App, tab: TabId) -> &PdfView {
    app.pdf(tab).expect("the tab shows a PDF")
}

/// The point `[x, y]` of the page `page`, in its own points from its
/// top-left corner, in points from the top-left corner of the laid-out
/// pages.
fn at(app: &App, tab: TabId, page: usize, [x, y]: [f32; 2]) -> [f32; 2] {
    let pdf = view(app, tab);
    let [left, top, _, _] = pdf.page_rect(page).unwrap();
    [left + x * pdf.scale(), top + y * pdf.scale()]
}

/// Wait until the text of the page `page` is read, which the I-beam over
/// `point`, on its text, tells.
fn wait_for_text(app: &mut App, tab: TabId, page: usize, point: [f32; 2]) {
    wait_until(app, "the page's text is read", |app| {
        view(app, tab).over_text(at(app, tab, page, point))
    });
}

fn selected(app: &App, tab: TabId) -> Option<String> {
    view(app, tab).selected_text()
}

fn copies(system: &FakeSystem) -> Vec<String> {
    system
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Copy(text) => Some(text),
            _ => None,
        })
        .collect()
}

/// A press, a drag and a release from `from` to `to` on the page `page`,
/// in its own points.
fn drag(app: &mut App, tab: TabId, page: usize, from: [f32; 2], to: [f32; 2], now: Instant) {
    let from = at(app, tab, page, from);
    let to = at(app, tab, page, to);
    app.pdf_press(tab, from, false, now);
    app.pdf_drag(tab, to);
}

// In text.pdf, 24-point Helvetica lines start 72 points in, on baselines
// 92 and 122 points down, so each line's characters reach from 19.2
// points above its baseline to 4.8 below. On page 1, "First page." has
// "page." from 125.3 points in, and "An apple a day." has "An" to 101.4
// and "day." from 193.4. On page 2, "Second" ends 152 points in.
const FIRST_LINE: f32 = 85.0;
const SECOND_LINE: f32 = 115.0;

#[test]
fn a_drag_selects_the_characters_between_its_ends_across_lines_in_reading_order() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "text.pdf");
    show(&mut app, tab, 600.0);
    wait_for_text(&mut app, tab, 1, [80.0, SECOND_LINE]);
    assert!(!view(&app, tab).has_selection());
    assert!(!view(&app, tab).over_text(at(&app, tab, 1, [400.0, 400.0])));

    // From before "page." to after "An".
    let now = Instant::now();
    drag(
        &mut app,
        tab,
        1,
        [127.0, FIRST_LINE],
        [100.0, SECOND_LINE],
        now,
    );
    assert_eq!(selected(&app, tab).as_deref(), Some("page.\nAn"));
    // One rectangle on each line, where the characters lie.
    let rects = view(&app, tab).selection_rects(1);
    assert_eq!(rects.len(), 2, "{rects:?}");
    assert!((rects[0][0] - 125.3).abs() < 1.0, "{rects:?}");
    assert!((rects[0][1] - 72.8).abs() < 0.5, "{rects:?}");
    assert!((rects[1][0] - 72.0).abs() < 1.0, "{rects:?}");
    assert!((rects[1][0] + rects[1][2] - 101.4).abs() < 1.0, "{rects:?}");
    assert!(view(&app, tab).selection_rects(2).is_empty());

    // Backwards, the same text.
    drag(
        &mut app,
        tab,
        1,
        [100.0, SECOND_LINE],
        [127.0, FIRST_LINE],
        now + Duration::from_secs(1),
    );
    assert_eq!(selected(&app, tab).as_deref(), Some("page.\nAn"));

    // A point between two lines takes the nearer; one left of a line,
    // its start; one past its end, its end.
    app.pdf_drag(tab, at(&app, tab, 1, [127.0, 98.0]));
    assert_eq!(selected(&app, tab).as_deref(), Some("page.\nAn"));
    app.pdf_drag(tab, at(&app, tab, 1, [100.0, 101.0]));
    assert_eq!(
        selected(&app, tab),
        None,
        "the drag came back to where it started"
    );
    app.pdf_drag(tab, at(&app, tab, 1, [20.0, FIRST_LINE]));
    assert_eq!(selected(&app, tab).as_deref(), Some("First page.\nAn"));
    app.pdf_drag(tab, at(&app, tab, 1, [600.0, SECOND_LINE]));
    assert_eq!(selected(&app, tab).as_deref(), Some(" apple a day."));
}

#[test]
fn a_drag_onto_the_next_page_waits_for_its_text_and_selects_across_the_pages() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "text.pdf");
    // Only page 1 shows, so only its text is read.
    show(&mut app, tab, 600.0);
    wait_for_text(&mut app, tab, 1, [80.0, SECOND_LINE]);

    drag(
        &mut app,
        tab,
        1,
        [195.0, SECOND_LINE],
        [500.0, SECOND_LINE],
        Instant::now(),
    );
    assert_eq!(selected(&app, tab).as_deref(), Some("day."));
    app.pdf_drag(tab, at(&app, tab, 2, [150.0, FIRST_LINE]));
    wait_until(&mut app, "the drag reaches page 2", |app| {
        selected(app, tab).as_deref() == Some("day.\nSecond")
    });
    let pdf = view(&app, tab);
    assert_eq!(pdf.selection_rects(1).len(), 1);
    assert_eq!(pdf.selection_rects(2).len(), 1);
    assert_eq!(pdf.selected_text_on(1).as_deref(), Some("day."));
    assert_eq!(pdf.selected_text_on(2).as_deref(), Some("Second"));
    assert_eq!(pdf.selected_text_on(3), None);

    // The gap between the pages: its upper half is page 1's, past its
    // text, and its lower half page 2's, before its text.
    let [_, top, _, height] = pdf.page_rect(1).unwrap();
    let bottom = top + height;
    app.pdf_drag(tab, [300.0, bottom + 2.0]);
    assert_eq!(selected(&app, tab).as_deref(), Some("day."));
    app.pdf_press(
        tab,
        at(&app, tab, 2, [150.0, FIRST_LINE]),
        false,
        Instant::now(),
    );
    app.pdf_drag(tab, [300.0, bottom + 2.0]);
    assert_eq!(selected(&app, tab).as_deref(), Some("Second"));
    assert!(view(&app, tab).selection_rects(1).is_empty());
    app.pdf_drag(tab, [300.0, bottom + 10.0]);
    assert_eq!(selected(&app, tab).as_deref(), Some("Second"));
}

#[test]
fn a_press_on_a_page_whose_text_isnt_read_yet_selects_once_it_is() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "text.pdf");

    // Nothing showed, so no page's text was asked for.
    let now = Instant::now();
    let word = at(&app, tab, 1, [130.0, SECOND_LINE]);
    app.pdf_press(tab, word, false, now);
    app.pdf_press(tab, word, false, now + Duration::from_millis(100));
    wait_until(&mut app, "the word is selected", |app| {
        selected(app, tab).as_deref() == Some("apple")
    });
}

#[test]
fn a_double_click_selects_a_word_a_triple_click_a_line_and_a_drag_after_goes_by_them() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "text.pdf");
    show(&mut app, tab, 600.0);
    wait_for_text(&mut app, tab, 1, [80.0, SECOND_LINE]);
    let apple = at(&app, tab, 1, [130.0, SECOND_LINE]);
    let now = Instant::now();

    app.pdf_press(tab, apple, false, now);
    assert_eq!(selected(&app, tab), None);
    app.pdf_press(tab, apple, false, now + Duration::from_millis(200));
    assert_eq!(selected(&app, tab).as_deref(), Some("apple"));
    // Dragging onto "a" of "a day" takes it whole, and the space before.
    app.pdf_drag(tab, at(&app, tab, 1, [180.0, SECOND_LINE]));
    assert_eq!(selected(&app, tab).as_deref(), Some("apple a"));
    // Back over "An", whole, keeps "apple".
    app.pdf_drag(tab, at(&app, tab, 1, [95.0, SECOND_LINE]));
    assert_eq!(selected(&app, tab).as_deref(), Some("An apple"));

    app.pdf_press(tab, apple, false, now + Duration::from_millis(400));
    assert_eq!(selected(&app, tab).as_deref(), Some("An apple a day."));
    // Dragging up a line takes it whole.
    app.pdf_drag(tab, at(&app, tab, 1, [100.0, FIRST_LINE]));
    assert_eq!(
        selected(&app, tab).as_deref(),
        Some("First page.\nAn apple a day.")
    );

    // A fourth click starts over, and a press elsewhere or later is a
    // click of its own.
    app.pdf_press(tab, apple, false, now + Duration::from_millis(600));
    assert_eq!(selected(&app, tab), None);
    app.pdf_press(tab, apple, false, now + Duration::from_millis(1500));
    app.pdf_press(
        tab,
        at(&app, tab, 1, [200.0, SECOND_LINE]),
        false,
        now + Duration::from_millis(1600),
    );
    assert_eq!(selected(&app, tab), None);
}

#[test]
fn shift_moves_the_end_of_the_selection_and_escape_or_a_click_clears_it() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "text.pdf");
    show(&mut app, tab, 900.0);
    wait_for_text(&mut app, tab, 1, [80.0, SECOND_LINE]);
    let now = Instant::now();

    drag(
        &mut app,
        tab,
        1,
        [60.0, SECOND_LINE],
        [165.0, SECOND_LINE],
        now,
    );
    assert_eq!(selected(&app, tab).as_deref(), Some("An apple"));
    app.pdf_press(
        tab,
        at(&app, tab, 1, [500.0, SECOND_LINE]),
        true,
        now + Duration::from_secs(1),
    );
    assert_eq!(selected(&app, tab).as_deref(), Some("An apple a day."));
    // Shift and a drag keep moving the end, here back before the start.
    app.pdf_drag(tab, at(&app, tab, 1, [127.0, FIRST_LINE]));
    assert_eq!(selected(&app, tab).as_deref(), Some("page."));

    app.pdf_clear_selection(tab);
    assert!(!view(&app, tab).has_selection());

    // A click without a drag, on text or in a margin, selects nothing.
    drag(
        &mut app,
        tab,
        1,
        [60.0, SECOND_LINE],
        [165.0, SECOND_LINE],
        now + Duration::from_secs(2),
    );
    assert!(view(&app, tab).has_selection());
    app.pdf_press(
        tab,
        at(&app, tab, 1, [400.0, 500.0]),
        false,
        now + Duration::from_secs(3),
    );
    assert!(!view(&app, tab).has_selection());
}

#[test]
fn select_all_takes_every_pages_text_and_copy_waits_until_its_read() {
    let system = FakeSystem::new();
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app_with(system.clone());
    let tab = open(&mut app, "text.pdf");

    // Copy with nothing selected leaves the clipboard alone.
    app.copy_pdf_selection(tab);
    assert!(copies(&system).is_empty());

    // No page's text is read yet, so the copy waits for it.
    app.pdf_select_all(tab);
    assert!(view(&app, tab).has_selection());
    app.copy_pdf_selection(tab);
    let all = "First page.\nAn apple a day.\nSecond page.\nNo fruit here.\n\
               Third page.\nApple and apple again.";
    wait_until(&mut app, "the copy happens", |_| {
        !copies(&system).is_empty()
    });
    assert_eq!(copies(&system), [all]);
    assert_eq!(selected(&app, tab).as_deref(), Some(all));

    // Once read, a copy happens at once, and only once.
    app.copy_pdf_selection(tab);
    assert_eq!(copies(&system), [all, all]);
    for _ in 0..10 {
        app.poll();
    }
    assert_eq!(copies(&system).len(), 2);
}

#[test]
fn a_pdf_without_text_selects_nothing() {
    let system = FakeSystem::new();
    let scan = pdf_of(&[(b"0 0 1 rg 72 72 400 600 re f", 0, LETTER)]);
    let fixture = Fixture::new(&[("scan.pdf", &scan)]);
    let mut app = fixture.app_with(system.clone());
    let tab = open(&mut app, "scan.pdf");
    show(&mut app, tab, 600.0);

    let now = Instant::now();
    drag(&mut app, tab, 1, [100.0, 100.0], [300.0, 400.0], now);
    assert!(!view(&app, tab).has_selection());
    app.pdf_select_all(tab);
    wait_until(&mut app, "select all finds no text", |app| {
        !view(app, tab).has_selection()
    });
    app.copy_pdf_selection(tab);
    for _ in 0..10 {
        app.poll();
    }
    assert!(copies(&system).is_empty());
    assert!(!view(&app, tab).over_text(at(&app, tab, 1, [100.0, 100.0])));
}

#[test]
fn the_selection_clears_when_the_pdf_changes_on_disk() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "text.pdf");
    show(&mut app, tab, 600.0);
    wait_for_text(&mut app, tab, 1, [80.0, SECOND_LINE]);
    drag(
        &mut app,
        tab,
        1,
        [60.0, SECOND_LINE],
        [165.0, SECOND_LINE],
        Instant::now(),
    );
    assert!(view(&app, tab).has_selection());

    support::write(&fixture.root, "text.pdf", &pdf("tall.pdf"));
    wait_until(&mut app, "the new file shows", |app| {
        let pdf = view(app, tab);
        pdf.state() == &PdfState::Ready && pdf.page_count() == 2
    });
    assert!(!view(&app, tab).has_selection());
    assert_eq!(selected(&app, tab), None);
}

#[test]
fn a_selection_follows_the_text_at_any_zoom() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "text.pdf");
    show(&mut app, tab, 600.0);
    wait_for_text(&mut app, tab, 1, [80.0, SECOND_LINE]);
    let now = Instant::now();
    drag(
        &mut app,
        tab,
        1,
        [127.0, FIRST_LINE],
        [100.0, SECOND_LINE],
        now,
    );
    let at_one = view(&app, tab).selection_rects(1);

    app.pdf_zoom_by(tab, 2.0, [0.0, 0.0]);
    let pdf = view(&app, tab);
    assert_eq!(pdf.scale(), 2.0);
    let at_two = pdf.selection_rects(1);
    for (one, two) in at_one.iter().zip(&at_two) {
        assert_eq!(one.map(|side| side * 2.0), *two);
    }
    // The same places on the page, twice as far apart, select the same.
    drag(
        &mut app,
        tab,
        1,
        [127.0, FIRST_LINE],
        [100.0, SECOND_LINE],
        now + Duration::from_secs(1),
    );
    assert_eq!(selected(&app, tab).as_deref(), Some("page.\nAn"));
}

#[test]
fn text_on_a_turned_page_and_accented_text_select_by_character() {
    // A page turned a quarter clockwise: the line drawn 72 points in on a
    // baseline 700 points up reads down from 72 points below the top,
    // 700 points from the left. Then "Café crème", whose "é" and "è" the
    // Windows encoding writes in one byte and UTF-8 in two.
    let turned = pdf_of(&[
        (b"BT /F1 24 Tf 72 700 Td (Turned text) Tj ET", 90, LETTER),
        (
            b"BT /F1 24 Tf 72 700 Td (Caf\xe9 cr\xe8me) Tj ET",
            0,
            LETTER,
        ),
    ]);
    let fixture = Fixture::new(&[("turned.pdf", &turned)]);
    let mut app = fixture.app();
    let tab = open(&mut app, "turned.pdf");
    assert_eq!(view(&app, tab).page_size(1), Some([792.0, 612.0]));
    show(&mut app, tab, 2000.0);
    wait_for_text(&mut app, tab, 1, [708.0, 80.0]);
    wait_for_text(&mut app, tab, 2, [80.0, 85.0]);
    let now = Instant::now();

    // "Turned" runs 74.7 points down.
    drag(&mut app, tab, 1, [708.0, 73.0], [708.0, 145.0], now);
    assert_eq!(selected(&app, tab).as_deref(), Some("Turned"));
    let rects = view(&app, tab).selection_rects(1);
    assert_eq!(rects.len(), 1);
    assert!(
        rects[0][3] > rects[0][2],
        "a turned line is taller than wide"
    );

    // "Café" runs 50.7 points from 72.
    drag(
        &mut app,
        tab,
        2,
        [60.0, 85.0],
        [121.0, 85.0],
        now + Duration::from_secs(1),
    );
    assert_eq!(selected(&app, tab).as_deref(), Some("Café"));
    let line = at(&app, tab, 2, [80.0, 85.0]);
    let later = now + Duration::from_secs(2);
    for offset in [0, 100, 200] {
        app.pdf_press(tab, line, false, later + Duration::from_millis(offset));
    }
    assert_eq!(selected(&app, tab).as_deref(), Some("Café crème"));
}
