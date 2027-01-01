//! Fenced `mermaid` code blocks render through `DiagramRenderer` when the
//! caret is outside the block, reveal raw source when the caret enters, fall
//! back to raw code when pending or failing, and leave the note byte-for-byte
//! unchanged.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use editor_egui::{DiagramMetrics, DiagramRenderer};
use egui_kittest::kittest::Queryable as _;

use crate::support;
use support::{caret_at, drew_text, editor, find, harness_with, hid_text};

#[derive(Clone, Default)]
struct RecordingDiagrams {
    calls: Arc<Mutex<Vec<(String, bool)>>>,
    shown: Arc<Mutex<Vec<String>>>,
}

impl RecordingDiagrams {
    fn calls(&self) -> Vec<(String, bool)> {
        self.calls.lock().unwrap().clone()
    }

    fn shown(&self) -> Vec<String> {
        self.shown.lock().unwrap().clone()
    }
}

impl DiagramRenderer for RecordingDiagrams {
    fn measure(&self, source: &str, dark_mode: bool) -> Option<DiagramMetrics> {
        self.calls
            .lock()
            .unwrap()
            .push((source.to_owned(), dark_mode));
        Some(DiagramMetrics {
            width: 240.0,
            height: 120.0,
        })
    }

    fn show(&self, _ui: &mut egui::Ui, source: &str, _dark_mode: bool, _rect: egui::Rect) {
        self.shown.lock().unwrap().push(source.to_owned());
    }
}

#[derive(Clone, Default)]
struct FailingDiagrams(Arc<Mutex<Vec<String>>>);

impl DiagramRenderer for FailingDiagrams {
    fn measure(&self, source: &str, _dark_mode: bool) -> Option<DiagramMetrics> {
        self.0.lock().unwrap().push(source.to_owned());
        None
    }

    fn show(&self, _ui: &mut egui::Ui, _source: &str, _dark_mode: bool, _rect: egui::Rect) {}
}

#[derive(Clone, Default)]
struct DelayedDiagrams {
    ready: Arc<AtomicBool>,
    seq: Arc<AtomicU64>,
}

impl DelayedDiagrams {
    fn mark_ready(&self) {
        self.ready.store(true, Ordering::Release);
        self.seq.fetch_add(1, Ordering::Release);
    }
}

impl DiagramRenderer for DelayedDiagrams {
    fn measure(&self, _source: &str, _dark_mode: bool) -> Option<DiagramMetrics> {
        self.ready
            .load(Ordering::Acquire)
            .then_some(DiagramMetrics {
                width: 180.0,
                height: 90.0,
            })
    }

    fn show(&self, _ui: &mut egui::Ui, _source: &str, _dark_mode: bool, _rect: egui::Rect) {}

    fn seq(&self) -> u64 {
        self.seq.load(Ordering::Acquire)
    }
}

#[test]
fn renders_mermaid_block_when_unrevealed_and_reveals_on_caret() {
    let note = "intro\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\noutro\n";
    let recorder = RecordingDiagrams::default();
    let r = recorder.clone();
    let mut harness = harness_with(note, move |editor| {
        editor.set_diagram_renderer(Box::new(r.clone()));
    });

    let calls = recorder.calls();
    assert!(
        calls
            .iter()
            .any(|(src, _)| src == "flowchart LR\n  A --> B"),
        "expected mermaid source passed to renderer, got {calls:?}"
    );
    assert!(
        recorder
            .shown()
            .iter()
            .any(|src| src == "flowchart LR\n  A --> B")
    );
    let body = find(editor(&harness), "flowchart LR");
    assert!(hid_text(editor(&harness), body));

    // Byte-for-byte identity while rendered.
    assert_eq!(editor(&harness).text(), note);

    // Move caret inside the mermaid block -> reveals raw editable source.
    caret_at(&mut harness, body.0);
    let body = find(editor(&harness), "flowchart LR");
    assert!(drew_text(editor(&harness), body));
    assert_eq!(editor(&harness).text(), note);
}

#[test]
fn falls_back_to_raw_code_when_renderer_fails_or_is_not_mermaid() {
    let note = "intro\n\n```mermaid\nbad syntax\n```\n\n```rust\nfn main() {}\n```\n";
    let failing = FailingDiagrams::default();
    let f = failing.clone();
    let harness = harness_with(note, move |editor| {
        editor.set_diagram_renderer(Box::new(f.clone()));
    });

    let mermaid_body = find(editor(&harness), "bad syntax");
    assert!(drew_text(editor(&harness), mermaid_body));
    let rust_body = find(editor(&harness), "fn main() {}");
    assert!(drew_text(editor(&harness), rust_body));
    let called = failing.0.lock().unwrap().clone();
    assert!(called.iter().all(|s| s == "bad syntax"), "got {called:?}");
    assert_eq!(editor(&harness).text(), note);
}

#[test]
fn delayed_diagram_switches_from_raw_to_rendered_when_seq_advances() {
    let note = "intro\n\n```mermaid\nflowchart TD\n  X --> Y\n```\n";
    let delayed = DelayedDiagrams::default();
    let d = delayed.clone();
    let mut harness = harness_with(note, move |editor| {
        editor.set_diagram_renderer(Box::new(d.clone()));
    });

    let body = find(editor(&harness), "flowchart TD");
    assert!(drew_text(editor(&harness), body));

    delayed.mark_ready();
    harness.run();

    let body = find(editor(&harness), "flowchart TD");
    assert!(hid_text(editor(&harness), body));
    assert_eq!(editor(&harness).text(), note);
}

#[test]
fn code_and_diagram_buttons_toggle_between_modes() {
    let note = "intro\n\n```mermaid\nflowchart LR\n  A --> B\n```\n\noutro\n";
    let recorder = RecordingDiagrams::default();
    let r = recorder.clone();
    let mut harness = harness_with(note, move |editor| {
        editor.set_diagram_renderer(Box::new(r.clone()));
    });

    // Starts rendered as diagram with a "Code" button.
    let body = find(editor(&harness), "flowchart LR");
    assert!(hid_text(editor(&harness), body));
    harness.get_by_label("Code").click();
    harness.run();

    // Clicking "Code" reveals raw editable source and offers "Diagram".
    let body = find(editor(&harness), "flowchart LR");
    assert!(drew_text(editor(&harness), body));
    assert_eq!(editor(&harness).text(), note);

    harness.get_by_label("Diagram").click();
    harness.run();

    // Clicking "Diagram" returns cleanly to rendered mode.
    let body = find(editor(&harness), "flowchart LR");
    assert!(hid_text(editor(&harness), body));
    assert!(harness.query_by_label("Code").is_some());
    assert_eq!(editor(&harness).text(), note);

    // Even entering via caret directly still offers a working "Diagram" button back.
    caret_at(&mut harness, body.0);
    harness.run();
    let body = find(editor(&harness), "flowchart LR");
    assert!(drew_text(editor(&harness), body));
    harness.get_by_label("Diagram").click();
    harness.run();

    let body = find(editor(&harness), "flowchart LR");
    assert!(hid_text(editor(&harness), body));
    assert_eq!(editor(&harness).text(), note);
}
