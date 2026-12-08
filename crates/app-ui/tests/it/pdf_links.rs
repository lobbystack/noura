//! Links inside a PDF tab, through the pointer and AccessKit: the pointer
//! turns to a hand over a link, a web link shows its address, a click
//! follows the link, a drag that starts on one selects text, and each link
//! reads as a link a screen reader can follow.

use crate::support;

use app_core::Platform;
use egui::{CursorIcon, Event, Modifiers, PointerButton, Pos2, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use std::sync::Arc;
use support::{FakePicker, FakeSystem, create_workspace, harness_with, settle, step_until};

type Ui = Harness<'static, app_ui::NouraUi>;

/// A PDF of the objects `objects`, numbered from 1, the first its
/// catalog.
pub fn build(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{body}\nendobj\n", index + 1).bytes());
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

/// A content stream holding `content`.
pub fn stream(content: &str) -> String {
    format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// Two Letter pages. On page 1, 24-point Helvetica lines on baselines 92,
/// 152 and 212 points down read "Chapter two", under a link to 92 points
/// down page 2, "Read the paper", under a link to a web page, and "Plain
/// words", under no link.
fn linked_pdf() -> Vec<u8> {
    let page = |contents: u32, annots: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {contents} 0 R /Annots [{annots}] >>"
        )
    };
    build(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [4 0 R 6 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        page(5, "8 0 R 9 0 R"),
        stream(
            "BT /F1 24 Tf 72 700 Td (Chapter two) Tj 0 -60 Td (Read the paper) Tj \
             0 -60 Td (Plain words) Tj ET",
        ),
        page(7, ""),
        stream("BT /F1 24 Tf 72 700 Td (Second page.) Tj ET"),
        "<< /Type /Annot /Subtype /Link /Rect [70 690 250 724] /Dest [6 0 R /XYZ 0 700 null] >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [70 630 250 664] \
         /A << /S /URI /URI (https://example.com/paper) >> >>"
            .to_owned(),
    ])
}

/// The point `[x, y]` of page 1, in its own points from its top-left
/// corner, on the screen.
fn on_page(harness: &Ui, [x, y]: [f32; 2]) -> Pos2 {
    let page = harness
        .get_by_role_and_label(Role::Image, "Page 1 of 2")
        .rect();
    let scale = page.width() / 612.0;
    page.min + egui::vec2(x, y) * scale
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn browsed(system: &FakeSystem) -> Vec<String> {
    system
        .calls()
        .into_iter()
        .filter_map(|call| call.strip_prefix("browse ").map(str::to_owned))
        .collect()
}

/// The pointer's shape over `at`, once it moved there.
fn cursor(harness: &mut Ui, at: Pos2) -> CursorIcon {
    harness.hover_at(at);
    harness.run_steps(2);
    harness.output().platform_output.cursor_icon
}

/// Where page 2's top shows, on the screen, if it shows.
fn second_page_top(harness: &Ui) -> Option<f32> {
    harness
        .query_by_role_and_label(Role::Image, "Page 2 of 2")
        .map(|page| page.rect().top())
}

/// Open linked.pdf from the tree in a workspace, and wait until its links
/// read as links.
fn open(system: &Arc<FakeSystem>) -> (Ui, [tempfile::TempDir; 2]) {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("linked.pdf"), linked_pdf()).unwrap();
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system.clone());
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "linked.pdf")
        .click();
    harness.run_steps(4);
    step_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "https://example.com/paper")
            .is_some()
    });
    (harness, [app_data, parent])
}

#[test]
fn the_pointer_shows_a_hand_and_the_address_over_a_link_and_a_click_follows_it() {
    let system = FakeSystem::new(Platform::current());
    let (mut harness, _dirs) = open(&system);
    harness.get_by_role_and_label(Role::Link, "Page 2");

    // A hand over each link, an I-beam over text without one, and the
    // arrow elsewhere, once the text is read.
    let chapter = on_page(&harness, [120.0, 85.0]);
    let paper = on_page(&harness, [120.0, 145.0]);
    let plain = on_page(&harness, [120.0, 205.0]);
    step_until(&mut harness, |harness| {
        harness.hover_at(plain);
        harness.output().platform_output.cursor_icon == CursorIcon::Text
    });
    assert_eq!(cursor(&mut harness, chapter), CursorIcon::PointingHand);
    assert_eq!(cursor(&mut harness, paper), CursorIcon::PointingHand);
    let blank = on_page(&harness, [400.0, 500.0]);
    assert_eq!(cursor(&mut harness, blank), CursorIcon::Default);

    // Over the web link, its address shows beside the pointer.
    harness.hover_at(paper);
    step_until(&mut harness, |harness| {
        harness
            .query_all_by_label("https://example.com/paper")
            .count()
            > 1
    });

    // A click opens it in the browser, and the pages stay put.
    let before = second_page_top(&harness);
    harness.input_mut().events.extend([
        Event::PointerMoved(paper),
        button(paper, true),
        button(paper, false),
    ]);
    harness.run_steps(2);
    assert_eq!(browsed(&system), ["https://example.com/paper"]);
    assert_eq!(second_page_top(&harness), before);

    // A click on the link to page 2 brings its place to the top of the
    // view: 92 points down page 2.
    harness.input_mut().events.extend([
        Event::PointerMoved(chapter),
        button(chapter, true),
        button(chapter, false),
    ]);
    harness.run_steps(4);
    let view = harness
        .get_by_role_and_label(Role::ScrollView, "Pages")
        .rect();
    let top = second_page_top(&harness).expect("page 2 shows");
    let scale = harness
        .get_by_role_and_label(Role::Image, "Page 2 of 2")
        .rect()
        .width()
        / 612.0;
    assert!(
        (top + 92.0 * scale - view.top()).abs() < 1.5,
        "page 2 starts at {top}, the view at {}",
        view.top()
    );
    assert_eq!(browsed(&system).len(), 1);
}

#[test]
fn a_drag_that_starts_on_a_link_selects_text_and_follows_nothing() {
    let system = FakeSystem::new(Platform::current());
    let (mut harness, _dirs) = open(&system);
    let from = on_page(&harness, [74.0, 145.0]);
    let to = on_page(&harness, [124.0, 205.0]);
    step_until(&mut harness, |harness| {
        harness.hover_at(to);
        harness.output().platform_output.cursor_icon == CursorIcon::Text
    });
    let before = second_page_top(&harness);

    harness
        .input_mut()
        .events
        .extend([Event::PointerMoved(from), button(from, true)]);
    harness.step();
    for step in 1..=4 {
        let at = from.lerp(to, step as f32 / 4.0);
        harness.input_mut().events.push(Event::PointerMoved(at));
        harness.step();
        // The I-beam shows through the drag, over the link too.
        assert_eq!(
            harness.output().platform_output.cursor_icon,
            CursorIcon::Text
        );
    }
    harness.input_mut().events.push(button(to, false));
    harness.run_steps(2);

    let selected: Vec<String> = harness
        .query_all_by_role_and_label(Role::Mark, "Selection")
        .filter_map(|mark| mark.value())
        .collect();
    assert_eq!(selected, ["Read the paper\nPlain"]);
    assert!(browsed(&system).is_empty());
    assert_eq!(second_page_top(&harness), before);
}

#[test]
fn a_screen_reader_follows_a_link_through_its_node() {
    let system = FakeSystem::new(Platform::current());
    let (mut harness, _dirs) = open(&system);
    harness
        .get_by_role_and_label(Role::Link, "https://example.com/paper")
        .click_accesskit();
    harness.run_steps(2);
    assert_eq!(browsed(&system), ["https://example.com/paper"]);

    harness
        .get_by_role_and_label(Role::Link, "Page 2")
        .click_accesskit();
    harness.run_steps(4);
    let view = harness
        .get_by_role_and_label(Role::ScrollView, "Pages")
        .rect();
    let top = second_page_top(&harness).expect("page 2 shows");
    assert!(top < view.top(), "page 2's top scrolled above the view");
}
