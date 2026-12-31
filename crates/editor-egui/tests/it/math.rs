//! Math draws as its source with the dollar signs hidden away from the
//! caret (or rendered through `MathRenderer` when available), prices and
//! shell variables stay prose, and display math passes unmodified source
//! (including multiline `\\` blocks) to the math renderer without bare
//! `\begin{align}` interception.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use editor_egui::input::{Event, Location, Region};
use editor_egui::{MathMetrics, MathRenderer};
use egui_kittest::kittest::Queryable as _;

use crate::support;
use support::{
    caret_at, drew_text, editor, editor_mut, find, find_after, harness, harness_with, hid_text,
};

#[derive(Clone, Default)]
struct RecordingMath(Arc<Mutex<Vec<(String, bool)>>>);

impl RecordingMath {
    fn calls(&self) -> Vec<(String, bool)> {
        self.0.lock().unwrap().clone()
    }
}

impl MathRenderer for RecordingMath {
    fn measure(&self, latex: &str, display: bool, _font_size: f32) -> Option<MathMetrics> {
        self.0.lock().unwrap().push((latex.to_owned(), display));
        Some(MathMetrics {
            width: 80.0,
            ascent: 20.0,
            descent: 10.0,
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

#[derive(Clone, Default)]
struct FailingMath(Arc<Mutex<Vec<String>>>);

impl MathRenderer for FailingMath {
    fn measure(&self, latex: &str, _display: bool, _font_size: f32) -> Option<MathMetrics> {
        self.0.lock().unwrap().push(latex.to_owned());
        None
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

#[derive(Clone, Default)]
struct DelayedMath {
    ready: Arc<AtomicBool>,
    seq: Arc<AtomicU64>,
}

impl DelayedMath {
    fn mark_ready(&self) {
        self.ready.store(true, Ordering::Release);
        self.seq.fetch_add(1, Ordering::Release);
    }
}

impl MathRenderer for DelayedMath {
    fn measure(&self, _latex: &str, _display: bool, _font_size: f32) -> Option<MathMetrics> {
        self.ready.load(Ordering::Acquire).then_some(MathMetrics {
            width: 60.0,
            ascent: 14.0,
            descent: 4.0,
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

    fn seq(&self) -> u64 {
        self.seq.load(Ordering::Acquire)
    }
}

#[test]
fn math_draws_its_source_and_hides_its_dollar_signs() {
    let note =
        "intro\n\nUse $x^2 + y^2$ and $$E = mc^2$$.\n\n$$\na*b*c\n$$\n\nIt costs $5 or $10.\n";
    let harness = harness(note);
    let editor = editor(&harness);

    for source in ["x^2 + y^2", "E = mc^2", "a*b*c", "It costs $5 or $10."] {
        assert!(drew_text(editor, find(editor, source)), "{source:?}");
    }
    let inline = find(editor, "$x^2");
    assert!(hid_text(editor, (inline.0, inline.0 + 1)));
    let display = find(editor, "$$E");
    assert!(hid_text(editor, (display.0, display.0 + 2)));
    let block = find_after(editor, "$$\n", 30);
    assert!(hid_text(editor, (block.0, block.0 + 2)));
}

#[test]
fn multiline_display_math_passes_unmodified_source_and_reveals_on_caret() {
    let note = "intro\n\n$$\na = b \\\\\n= c + d \\\\\n+ e \\\\\n- f\n$$\n";
    let recorder = RecordingMath::default();
    let r = recorder.clone();
    let mut harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(r.clone()));
    });

    let calls = recorder.calls();
    assert!(
        calls.iter().any(|(latex, display)| *display
            && !latex.contains('\x01')
            && latex.trim() == "a = b \\\\\n= c + d \\\\\n+ e \\\\\n- f"),
        "expected unmodified multiline latex, got {calls:?}"
    );
    let block = find(editor(&harness), "a = b");
    assert!(hid_text(editor(&harness), block));

    caret_at(&mut harness, block.0);
    assert!(drew_text(editor(&harness), block));
}

#[test]
fn multiline_display_math_adjacent_to_prose_renders_both() {
    let note = "intro\n\nBefore:\n$$\nx &= 1 \\\\\n&= y\n$$\nAfter.\n";
    let recorder = RecordingMath::default();
    let r = recorder.clone();
    let harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(r.clone()));
    });
    let ed = editor(&harness);

    assert!(drew_text(ed, find(ed, "Before:")));
    assert!(drew_text(ed, find(ed, "After.")));
    assert!(hid_text(ed, find(ed, "x &= 1")));
    let calls = recorder.calls();
    assert!(
        calls
            .iter()
            .any(|(latex, display)| *display && latex.trim() == "x &= 1 \\\\\n&= y"),
        "expected adjacent display math latex, got {calls:?}"
    );
}

#[test]
fn bare_align_without_dollars_stays_prose() {
    let note = "intro\n\n\\begin{align}\na &= b \\\\\nc &= d\n\\end{align}\n";
    let recorder = RecordingMath::default();
    let r = recorder.clone();
    let harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(r.clone()));
    });
    let ed = editor(&harness);

    assert!(
        recorder.calls().is_empty(),
        "bare align should not invoke math renderer: {:?}",
        recorder.calls()
    );
    assert!(drew_text(ed, find(ed, "\\begin{align}")));
}

#[test]
fn failed_math_falls_back_to_raw_source() {
    let note = "intro\n\nInline $\\badcmd{x}$ and\n\n$$\n\\badcmd{y}\n$$\n";
    let failing = FailingMath::default();
    let f = failing.clone();
    let harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(f.clone()));
    });
    let ed = editor(&harness);

    assert!(drew_text(ed, find(ed, "\\badcmd{x}")));
    assert!(drew_text(ed, find(ed, "\\badcmd{y}")));
    assert!(!failing.0.lock().unwrap().is_empty());
}

#[test]
fn async_math_seq_triggers_relayout() {
    let note = "intro\n\nFormula $x^2 + 1$ here.\n";
    let delayed = DelayedMath::default();
    let d = delayed.clone();
    let mut harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(d.clone()));
    });

    let formula = find(editor(&harness), "x^2 + 1");
    assert!(drew_text(editor(&harness), formula));

    delayed.mark_ready();
    harness.run_steps(2);
    assert!(hid_text(editor(&harness), formula));
}

#[test]
fn prices_shell_vars_code_and_escaped_dollars_never_invoke_renderer() {
    let note = "intro\n\n\
                Prices $5 and $10 or $5.00 to $10.50.\n\n\
                Env $HOME and $PATH.\n\n\
                Code `$x$` and `$$y$$`.\n\n\
                Escaped \\$x\\$.\n\n\
                ```\n$$\na + b\n$$\n```\n";
    let recorder = RecordingMath::default();
    let r = recorder.clone();
    let harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(r.clone()));
    });

    assert!(
        recorder.calls().is_empty(),
        "non-math dollars invoked renderer: {:?}",
        recorder.calls()
    );
    let ed = editor(&harness);
    assert!(drew_text(ed, find(ed, "Prices $5 and $10")));
    assert_eq!(ed.text(), note);
}

#[test]
fn byte_for_byte_unchanged_after_open_display_and_close() {
    let note = "Title\n\nCosts $5 and $10, inline $x^2 + y^2$, escaped \\$9.\n\n$$\n\\frac{a}{b}\n= c\n$$\n\nمرحبا $z$\n";
    let recorder = RecordingMath::default();
    let r = recorder.clone();
    let mut harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(r.clone()));
    });

    // Move caret into inline math, display math, and back out without editing.
    let inline = find(editor(&harness), "x^2");
    let block = find(editor(&harness), "\\frac{a}{b}");
    let title = find(editor(&harness), "Title").0;
    caret_at(&mut harness, inline.0);
    caret_at(&mut harness, block.0);
    caret_at(&mut harness, title);
    harness.run_steps(2);

    assert_eq!(editor(&harness).text(), note);
}

#[test]
fn edit_inside_revealed_math_supports_undo_and_redo() {
    let note = "intro\n\nInline $x^2$ end.\n";
    let recorder = RecordingMath::default();
    let r = recorder.clone();
    let mut harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(r.clone()));
    });

    let x = find(editor(&harness), "x^2");
    caret_at(&mut harness, x.0);
    assert!(drew_text(editor(&harness), x));

    editor_mut(&mut harness).push_event(Event::Replace {
        region: Region::BetweenLocations {
            start: Location::Grapheme(x.0),
            end: Location::Grapheme(x.1),
        },
        text: "y^3".into(),
        advance_cursor: true,
    });
    harness.run_steps(2);
    assert_eq!(editor(&harness).text(), "intro\n\nInline $y^3$ end.\n");

    editor_mut(&mut harness).push_event(Event::Undo);
    harness.run_steps(2);
    assert_eq!(editor(&harness).text(), note);

    editor_mut(&mut harness).push_event(Event::Redo);
    harness.run_steps(2);
    assert_eq!(editor(&harness).text(), "intro\n\nInline $y^3$ end.\n");
}

#[test]
fn display_math_in_blockquote_strips_prefix_for_renderer() {
    let note = "intro\n\n> $$\n> a = b \\\\\n> = c\n> $$\n";
    let recorder = RecordingMath::default();
    let r = recorder.clone();
    let harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(r.clone()));
    });

    let calls = recorder.calls();
    assert!(
        calls
            .iter()
            .any(|(latex, display)| *display && latex.trim() == "a = b \\\\\n= c"),
        "expected blockquote prefixes stripped, got {calls:?}"
    );
    assert_eq!(editor(&harness).text(), note);
}

#[test]
fn rendered_math_exposes_accesskit_math_role() {
    let note = "intro\n\nInline $e^{i\\pi}$ end.\n";
    let recorder = RecordingMath::default();
    let r = recorder.clone();
    let harness = harness_with(note, move |editor| {
        editor.set_math_renderer(Box::new(r.clone()));
    });

    let node = harness.query_by_label("e^{i\\pi}");
    assert!(node.is_some(), "expected AccessKit math node");
}
