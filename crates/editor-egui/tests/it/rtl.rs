//! Right-to-left (RTL) and bidirectional text layout, shaping, block
//! mirroring, hit-testing, disjoint selection rects, keyboard navigation,
//! frontmatter `dir:` overrides, math interop, AccessKit runs, and
//! byte-for-byte identity.

use std::sync::{Arc, Mutex, OnceLock};

use editor_core::bidi::Direction;
use editor_core::offset_types::Grapheme;
use editor_egui::input::Event;
use editor_egui::{Editor, MathMetrics, MathRenderer, MdConfig};
use egui::accesskit::{Role, TextDirection};
use egui::{Key, Modifiers, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use glyphon::FontSystem;

use crate::support;
use support::{caret_at, editor, editor_mut, find};

type EditorHarness = Harness<'static, Option<Editor>>;

fn system_font_system() -> Arc<Mutex<FontSystem>> {
    static FS: OnceLock<Arc<Mutex<FontSystem>>> = OnceLock::new();
    FS.get_or_init(|| {
        let mut db = editor_egui::fonts::default_font_database();
        db.load_system_fonts();
        Arc::new(Mutex::new(FontSystem::new_with_locale_and_db(
            "en-US".into(),
            db,
        )))
    })
    .clone()
}

#[derive(Clone, Default)]
struct StubMath;

impl MathRenderer for StubMath {
    fn measure(&self, latex: &str, display: bool, font_size: f32) -> Option<MathMetrics> {
        let w = (latex.chars().count().max(1) as f32) * font_size * 0.5;
        Some(MathMetrics {
            width: w,
            ascent: if display { font_size } else { font_size * 0.8 },
            descent: font_size * 0.2,
        })
    }

    fn show(
        &self,
        _ui: &mut egui::Ui,
        _latex: &str,
        _display: bool,
        _font_size: f32,
        _color: egui::Color32,
        _rect: egui::Rect,
    ) {
    }
}

fn rtl_harness(note: &'static str) -> EditorHarness {
    rtl_harness_with(note, |_| {})
}

fn rtl_harness_with(note: &'static str, setup: impl Fn(&mut Editor) + 'static) -> EditorHarness {
    let fs = system_font_system();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(move |ctx| {
            editor_egui::install_font_system(ctx, Arc::clone(&fs));
        })
        .build_ui_state(
            move |ui, editor: &mut Option<Editor>| {
                editor
                    .get_or_insert_with(|| {
                        let mut ed = Editor::new(ui.ctx(), note, MdConfig::default());
                        ed.set_math_renderer(Box::new(StubMath));
                        setup(&mut ed);
                        ed
                    })
                    .show(ui);
            },
            None,
        );
    harness.run_steps(2);
    harness
}

fn press(harness: &mut EditorHarness, modifiers: Modifiers, key: Key, times: usize) {
    for _ in 0..times {
        harness.key_press_modifiers(modifiers, key);
        harness.run_steps(1);
    }
}

fn caret_x(editor: &Editor, offset: Grapheme) -> f32 {
    editor
        .edit
        .cursor_line(offset)
        .map(|[top, _]| top.x)
        .unwrap_or_else(|| panic!("no caret geometry for offset {offset:?}"))
}

fn span_x_range(editor: &Editor, needle: &str) -> (f32, f32) {
    let range = find(editor, needle);
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    for span in editor.painted_spans() {
        if span.glyphs && span.source_range.0 < range.1 && span.source_range.1 > range.0 {
            min_x = min_x.min(span.rect.left());
            max_x = max_x.max(span.rect.right());
        }
    }
    assert!(
        min_x.is_finite(),
        "no painted span found for {needle:?} ({range:?})"
    );
    (min_x, max_x)
}

#[test]
fn rtl_paragraphs_headings_and_ltr_paragraph_align_by_first_strong() {
    let note = "# عنوان عربي\n\n\
                مرحبا بالعالم\n\n\
                سلام دنیا\n\n\
                שלום עולם\n\n\
                Hello English world\n";
    let harness = rtl_harness(note);
    let ed = editor(&harness);

    let (_h_min, h_max) = span_x_range(ed, "عنوان عربي");
    let (_ar_min, ar_max) = span_x_range(ed, "مرحبا بالعالم");
    let (_fa_min, fa_max) = span_x_range(ed, "سلام دنیا");
    let (_he_min, he_max) = span_x_range(ed, "שלום עולם");
    let (en_min, _en_max) = span_x_range(ed, "Hello English world");

    // RTL blocks right-align far to the right of LTR content's left edge.
    for (label, max_x) in [
        ("heading", h_max),
        ("arabic", ar_max),
        ("persian", fa_max),
        ("hebrew", he_max),
    ] {
        assert!(
            max_x > en_min + 400.0,
            "{label} should be right-aligned (max_x={max_x}, en_min={en_min})"
        );
    }
    // All RTL lines align tightly to the same right edge.
    assert!(
        (ar_max - fa_max).abs() < 4.0 && (ar_max - he_max).abs() < 4.0,
        "RTL right edges should match: ar={ar_max}, fa={fa_max}, he={he_max}"
    );
}

#[test]
fn arabic_words_and_inline_spans_reorder_right_to_left() {
    let note = "مرحبا **بالعالم** [رابط](https://example.com) نهاية\n";
    let harness = rtl_harness(note);
    let ed = editor(&harness);

    let (first_min, first_max) = span_x_range(ed, "مرحبا");
    let (bold_min, bold_max) = span_x_range(ed, "بالعالم");
    let (link_min, link_max) = span_x_range(ed, "رابط");
    let (last_min, last_max) = span_x_range(ed, "نهاية");

    assert!(
        first_min > bold_min && bold_min > link_min && link_min > last_min,
        "expected RTL visual order right-to-left: first=({first_min},{first_max}), bold=({bold_min},{bold_max}), link=({link_min},{link_max}), last=({last_min},{last_max})"
    );
    assert!(
        (first_min - bold_max).abs() < 20.0,
        "expected bold span adjacent to preceding word without giant gap"
    );
    let _ = (link_max, last_max);
}

#[test]
fn mid_word_bold_in_arabic_keeps_contiguous_line_and_joins() {
    // Inside `**كت**اب`, `ت` joins left to `ا`. Check both unrevealed (the
    // halves touch directly) and revealed (caret inside `**`).
    let note = "**كت**اب جديد\n";
    let mut harness = rtl_harness(note);
    let end_word = find(editor(&harness), "جديد");
    caret_at(&mut harness, end_word.0);
    let ed = editor(&harness);

    let (part1_min, part1_max) = span_x_range(ed, "كت");
    let (part2_min, part2_max) = span_x_range(ed, "اب");
    let (word2_min, _word2_max) = span_x_range(ed, "جديد");

    assert!(
        part1_min >= part2_max - 1.0 && part2_min > word2_min,
        "mid-word bold Arabic (unrevealed) should keep logical RTL order: كت=({part1_min},{part1_max}), اب=({part2_min},{part2_max}), جديد_min={word2_min}"
    );
    assert!(
        (part1_min - part2_max).abs() < 2.0,
        "mid-word bold halves should touch when unrevealed: part1_min={part1_min}, part2_max={part2_max}"
    );

    // Revealed: caret at 0 shows `**` syntax around `كت`, still in RTL order.
    caret_at(&mut harness, Grapheme(0));
    let ed = editor(&harness);
    let (r1_min, r1_max) = span_x_range(ed, "كت");
    let (r2_min, r2_max) = span_x_range(ed, "اب");
    assert!(
        r1_min > r2_max - 1.0,
        "mid-word bold Arabic (revealed) should keep logical RTL order: كت=({r1_min},{r1_max}), اب=({r2_min},{r2_max})"
    );
}

#[test]
fn arabic_heading_disables_letter_spacing() {
    let note = "# مرحبا بالعالم\n";
    let harness = rtl_harness(note);
    let ed = editor(&harness);
    // Caret moves monotonically from right to left across the heading.
    let r = find(ed, "مرحبا");
    let mut prev_x = f32::INFINITY;
    for off in r.0.0..=r.1.0 {
        let x = caret_x(ed, Grapheme(off));
        assert!(x <= prev_x, "caret x should decrease across RTL heading");
        prev_x = x;
    }
    assert_eq!(ed.text(), note);
}

#[test]
fn mixed_arabic_english_and_math_preserve_visual_order() {
    let note = "مرحبا Hello $x^2$ بالعالم\n";
    let harness = rtl_harness(note);
    let ed = editor(&harness);

    let (ar1_min, _) = span_x_range(ed, "مرحبا");
    let (en_min, en_max) = span_x_range(ed, "Hello");
    let (ar2_min, ar2_max) = span_x_range(ed, "بالعالم");

    assert!(
        ar1_min > en_min && en_min > ar2_min,
        "mixed RTL+LTR+math should order right-to-left: ar1_min={ar1_min}, en=({en_min},{en_max}), ar2=({ar2_min},{ar2_max})"
    );
    // English word inside RTL still reads LTR internally (caret increases from `H` to `o`).
    let en = find(ed, "Hello");
    assert!(
        caret_x(ed, en.0) < caret_x(ed, en.1 - 1),
        "embedded English run should progress left-to-right: H={}, o={}",
        caret_x(ed, en.0),
        caret_x(ed, en.1 - 1)
    );
    assert_eq!(ed.text(), note);
}

#[test]
fn rtl_lists_tasks_and_blockquotes_mirror_gutter_to_right() {
    let note = "- عنصر أول\n\n\
                - [ ] مهمة\n\n\
                > اقتباس عربي\n\n\
                - English item\n";
    let harness = rtl_harness(note);
    let ed = editor(&harness);

    let (_ar_li_min, ar_li_max) = span_x_range(ed, "عنصر أول");
    let (_ar_task_min, ar_task_max) = span_x_range(ed, "مهمة");
    let (_ar_bq_min, ar_bq_max) = span_x_range(ed, "اقتباس عربي");
    let (en_li_min, _) = span_x_range(ed, "English item");

    let right_edge = ed.edit.renderer.width;
    let indent = ed.edit.renderer.layout.indent;
    assert!(
        ar_li_max < right_edge + 100.0 && ar_li_max > en_li_min + 400.0,
        "RTL list item text should sit on the right inside its right-hand gutter"
    );
    // All three mirrored RTL container texts stop one indent left of the outer right edge.
    assert!(
        (ar_li_max - ar_task_max).abs() < 4.0 && (ar_li_max - ar_bq_max).abs() < 4.0,
        "RTL containers should share the mirrored content right edge: li={ar_li_max}, task={ar_task_max}, bq={ar_bq_max}"
    );
    // Verify the gutter spacer fragment for the RTL list item sits to the right of its text.
    let li_prefix = find(ed, "- ");
    let prefix_frag = ed
        .edit
        .renderer
        .fragments
        .iter()
        .find(|f| f.source_range == li_prefix)
        .expect("RTL list item has gutter fragment");
    assert!(
        prefix_frag.rect.left() >= ar_li_max - 2.0
            && (prefix_frag.rect.width() - indent).abs() < 2.0,
        "RTL bullet gutter should sit right of text: gutter={:?}, text_max={ar_li_max}",
        prefix_frag.rect
    );
}

#[test]
fn rtl_click_hit_testing_places_caret_at_clicked_character() {
    let note = "أبجدهو\n";
    let harness = rtl_harness(note);
    let ed = editor(&harness);
    let layout = ed.edit.renderer.text_layout();
    let word = find(ed, "أبجدهو");

    let first_x = caret_x(ed, word.0);
    let mid_x = caret_x(ed, word.0 + 3);
    let end_x = caret_x(ed, word.1);
    let y = ed.edit.cursor_line(word.0).unwrap()[0].y + 8.0;

    assert!(first_x > mid_x && mid_x > end_x);
    assert_eq!(
        layout.pos_to_char_offset(Pos2::new(first_x + 2.0, y)),
        word.0
    );
    assert_eq!(layout.pos_to_char_offset(Pos2::new(end_x - 2.0, y)), word.1);
    let hit_mid = layout.pos_to_char_offset(Pos2::new(mid_x, y));
    assert!(
        (hit_mid.0 as isize - (word.0 + 3).0 as isize).abs() <= 1,
        "clicking middle of RTL word landed at {hit_mid:?}, expected near {:?}",
        word.0 + 3
    );
}

#[test]
fn mixed_bidi_selection_emits_disjoint_visual_rectangles() {
    let note = "مرحبا Hello\n";
    let harness = rtl_harness(note);
    let ed = editor(&harness);

    // Selecting logical range across the end of `مرحبا` into the start of `Hello`
    // ("با He") covers two disjoint visual intervals: `He` on the far left and
    // `با` in the middle, leaving `llo` unselected between them.
    let start = find(ed, "با").0;
    let end = find(ed, "He").1;
    let rects = ed.edit.range_rects((start, end));

    assert!(
        rects.len() >= 2,
        "expected disjoint visual selection rects on mixed BiDi line, got {rects:?}"
    );
    for r in &rects {
        assert!(
            r.width() > 0.0,
            "selection rect must not be inverted: {r:?}"
        );
    }
    assert!(
        rects[1].left() > rects[0].right() + 2.0,
        "disjoint selection rects must leave unselected gap between them: {rects:?}"
    );
}

#[test]
fn arrow_keys_home_end_backspace_and_undo_redo_work_without_looping() {
    let note = "مرحبا Hello\nسطر ثاني\n";
    let mut harness = rtl_harness(note);
    let line1 = find(editor(&harness), "مرحبا Hello");
    caret_at(&mut harness, line1.0);
    let ctx = harness.ctx.clone();
    editor_mut(&mut harness).focus(&ctx);
    harness.run_steps(1);

    // Press Left across the entire mixed BiDi line: x must move strictly left
    // until exiting to the next line, never trapping or oscillating.
    let mut seen_x = vec![caret_x(editor(&harness), editor(&harness).selection().1)];
    for _ in 0..11 {
        press(&mut harness, Modifiers::NONE, Key::ArrowLeft, 1);
        let cur = editor(&harness).selection().1;
        if cur >= find(editor(&harness), "سطر").0 {
            break;
        }
        let x = caret_x(editor(&harness), cur);
        assert!(
            x < *seen_x.last().unwrap() - 0.1,
            "ArrowLeft must move strictly left on mixed BiDi line; history={seen_x:?}, next={x} at {cur:?}"
        );
        seen_x.push(x);
    }

    // Home goes to start of line (visual right edge on RTL line), End goes to line end.
    caret_at(&mut harness, line1.0 + 3);
    press(&mut harness, Modifiers::NONE, Key::Home, 1);
    assert_eq!(editor(&harness).selection().1, line1.0);
    press(&mut harness, Modifiers::NONE, Key::End, 1);
    assert_eq!(editor(&harness).selection().1, line1.1);

    // Logical Backspace removes the last logical char (`o`), then undo/redo restores.
    press(&mut harness, Modifiers::NONE, Key::Backspace, 1);
    assert_eq!(editor(&harness).text(), "مرحبا Hell\nسطر ثاني\n");
    editor_mut(&mut harness).push_event(Event::Undo);
    harness.run_steps(1);
    assert_eq!(editor(&harness).text(), note);
    editor_mut(&mut harness).push_event(Event::Redo);
    harness.run_steps(1);
    assert_eq!(editor(&harness).text(), "مرحبا Hell\nسطر ثاني\n");
    editor_mut(&mut harness).push_event(Event::Undo);
    harness.run_steps(1);

    // Logical Backspace inside pure Arabic removes the immediately preceding Arabic letter.
    let ar_end = find(editor(&harness), "مرحبا").1;
    caret_at(&mut harness, ar_end);
    press(&mut harness, Modifiers::NONE, Key::Backspace, 1);
    assert_eq!(editor(&harness).text(), "مرحب Hello\nسطر ثاني\n");
}

#[test]
fn frontmatter_and_host_direction_overrides_apply() {
    let note_rtl = "---\ndir: rtl\n---\n\nHello world\n";
    let harness_rtl = rtl_harness(note_rtl);
    let ed_rtl = editor(&harness_rtl);
    let (_en_rtl_min, en_rtl_max) = span_x_range(ed_rtl, "Hello world");

    let note_ltr = "---\ndir: ltr\n---\n\nمرحبا بالعالم\n";
    let harness_ltr = rtl_harness(note_ltr);
    let ed_ltr = editor(&harness_ltr);
    let (ar_ltr_min, _ar_ltr_max) = span_x_range(ed_ltr, "مرحبا بالعالم");

    assert!(
        en_rtl_max > ar_ltr_min + 400.0,
        "dir: rtl should right-align English and dir: ltr should left-align Arabic: en_rtl_max={en_rtl_max}, ar_ltr_min={ar_ltr_min}"
    );

    // Host override (used by managed notes whose frontmatter lives outside the editor).
    let mut host_harness = rtl_harness_with("Hello managed note\n", |ed| {
        ed.set_direction(Some(Direction::Rtl));
    });
    host_harness.run_steps(1);
    let (_m_min, m_max) = span_x_range(editor(&host_harness), "Hello managed note");
    assert!(m_max > ar_ltr_min + 400.0);
}

#[test]
fn rtl_and_bidi_notes_stay_byte_for_byte_identical() {
    let note = "---\ntitle: تجربه\n---\n\n\
                # عنوان **رئيسي**\n\n\
                مرحبا **بالعالم** مع [رابط](https://example.com) و $x^2 + y^2$.\n\n\
                سلام دنیا — این یک آزمایش فارسی است.\n\n\
                שלום עולם עם טקסט English ו-`code`.\n\n\
                - [x] مهمة أولى\n\
                > اقتباس\n\n\
                | الاسم | القيمة |\n\
                | --- | --- |\n\
                | واحد | 1 |\n";
    let mut harness = rtl_harness(note);
    let positions = [
        find(editor(&harness), "عنوان").0,
        find(editor(&harness), "بالعالم").0,
        find(editor(&harness), "x^2").0,
        find(editor(&harness), "فارسی").0,
        find(editor(&harness), "שלום").0,
        find(editor(&harness), "مهمة").0,
        find(editor(&harness), "اقتباس").0,
        find(editor(&harness), "الاسم").0,
    ];
    for pos in positions {
        caret_at(&mut harness, pos);
    }
    harness.run_steps(2);
    assert_eq!(editor(&harness).text(), note);
}

#[test]
fn accesskit_reports_rtl_direction_and_non_negative_positions() {
    let note = "مرحبا بالعالم\n\nHello world\n";
    let harness = rtl_harness(note);
    let input = harness.get_by_role(Role::MultilineTextInput);
    let text_runs: Vec<_> = input
        .children()
        .filter(|child| child.accesskit_node().role() == Role::TextRun)
        .collect();
    assert!(!text_runs.is_empty());

    let rtl_run = text_runs
        .iter()
        .find(|n| {
            n.accesskit_node()
                .value()
                .is_some_and(|v| v.contains("مرحبا"))
        })
        .expect("expected AccessKit TextRun for Arabic line");
    let rtl_node = rtl_run.accesskit_node();
    assert_eq!(
        rtl_node.data().text_direction(),
        Some(TextDirection::RightToLeft)
    );
    if let Some(positions) = rtl_node.data().character_positions() {
        for &p in positions {
            assert!(
                p >= 0.0,
                "RTL AccessKit character position must be non-negative, got {p}"
            );
        }
    }

    let ltr_run = text_runs
        .iter()
        .find(|n| {
            n.accesskit_node()
                .value()
                .is_some_and(|v| v.contains("Hello"))
        })
        .expect("expected AccessKit TextRun for English line");
    assert_eq!(
        ltr_run.accesskit_node().data().text_direction(),
        Some(TextDirection::LeftToRight)
    );
}

#[test]
fn neutral_table_cells_inherit_rtl_table_direction() {
    let note = "| الاسم | القيمة |\n\
                | --- | --- |\n\
                | واحد | 1 |\n\n\
                after\n";
    let mut harness = rtl_harness(note);
    // Move caret out of the table so it renders as a grid instead of raw rows.
    let after = find(editor(&harness), "after").0;
    caret_at(&mut harness, after);
    let ed = editor(&harness);

    let (_hdr_min, hdr_max) = span_x_range(ed, "القيمة");
    let (_num_min, num_max) = span_x_range(ed, "1");
    assert!(
        (hdr_max - num_max).abs() < 4.0,
        "neutral numeric cell should right-align under RTL column header: hdr_max={hdr_max}, num_max={num_max}"
    );
}

#[test]
fn wrapped_bidi_heading_with_highlight_wikilinks_and_devanagari_has_disjoint_fragments() {
    let note = "---\ntitle: foo\n---\n\n> # **foo foo* foo foo foo* foo ==foo foo *foo hello *[[foo]] foo foo foo foo foo [[hello]] foo नमस्ते مرحبا**==\n";
    let mut harness = rtl_harness(note);
    // Test multiple widths so the heading wraps across rows and splits around
    // highlight, wikilink, Devanagari, and Arabic spans.
    let widths = [250.0, 350.0, 450.0, 550.0, 650.0, 750.0, 850.0];
    for width in widths {
        harness.set_size(egui::vec2(width, 600.0));
        harness.run_steps(2);
        let rects: Vec<egui::Rect> = editor(&harness)
            .edit
            .renderer
            .fragments
            .iter()
            .map(|f| f.rect)
            .filter(|r| r.width() > 0.01 && r.height() > 0.01)
            .collect();
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                let inter = rects[i].intersect(rects[j]);
                assert!(
                    !(inter.width() > 0.01 && inter.height() > 0.01),
                    "width={width}: overlapping fragments {i} ({:?}) and {j} ({:?})",
                    rects[i],
                    rects[j]
                );
            }
        }
    }
    assert_eq!(editor(&harness).text(), note);
}
