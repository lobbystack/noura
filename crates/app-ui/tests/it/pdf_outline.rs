//! The outline panel of a PDF tab, through the pointer and AccessKit: an
//! Outline button beside Thumbnails for a PDF with an outline, a tree of
//! its entries whose triangles show and hide the entries under them, and
//! a click on an entry that goes where it leads.

use crate::{
    pdf_links::{build, stream},
    support,
};

use app_core::{PAGE_GAP, Platform};
use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{FakePicker, FakeSystem, create_workspace, harness_with, settle, step_until};

type Ui = Harness<'static, app_ui::NouraUi>;

/// Three blank Letter pages with an outline: Chapter 1, open, with
/// Section 1.1 under it, leading to page 2, and Chapter 2, leading to
/// page 3.
fn outlined() -> Vec<u8> {
    let page = || "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 6 0 R >>";
    build(&[
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        page().to_owned(),
        page().to_owned(),
        page().to_owned(),
        stream("0.9 g 0 0 612 792 re f"),
        "<< /Type /Outlines /First 8 0 R /Last 10 0 R /Count 3 >>".to_owned(),
        "<< /Title (Chapter 1) /Next 10 0 R /First 9 0 R /Count 1 /Dest [3 0 R /Fit] >>".to_owned(),
        "<< /Title (Section 1.1) /Dest [4 0 R /Fit] >>".to_owned(),
        "<< /Title (Chapter 2) /Dest [5 0 R /Fit] >>".to_owned(),
    ])
}

/// A workspace holding `files`, with the first open in its tab.
fn open(files: &[(&str, Vec<u8>)]) -> (Ui, [tempfile::TempDir; 2]) {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    for (name, bytes) in files {
        std::fs::write(folder.join(name), bytes).unwrap();
    }
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::current()),
    );
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, files[0].0)
        .click();
    harness.run_steps(4);
    step_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Image, "Page 1 of 3")
            .is_some()
    });
    (harness, [app_data, parent])
}

fn click_at(harness: &mut Ui, pos: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    harness.input_mut().events.extend([
        egui::Event::PointerMoved(pos),
        button(true),
        button(false),
    ]);
    harness.step();
}

fn entries(harness: &Ui) -> Vec<(String, Option<bool>)> {
    harness
        .get_by_role_and_label(Role::Tree, "Outline")
        .query_all_by_role(Role::TreeItem)
        .map(|item| {
            (
                item.accesskit_node().label().unwrap_or_default(),
                item.accesskit_node().data().is_expanded(),
            )
        })
        .collect()
}

fn shows_page_at_top(harness: &Ui, label: &str) -> bool {
    let Some(page) = harness.query_by_role_and_label(Role::Image, label) else {
        return false;
    };
    let view = harness
        .get_by_role_and_label(Role::ScrollView, "Pages")
        .rect();
    (page.rect().top() - view.top() - PAGE_GAP).abs() < 1.0
}

#[test]
fn the_outline_panel_shows_and_hides_entries_and_goes_where_one_leads() {
    let (mut harness, _dirs) = open(&[("outlined.pdf", outlined())]);
    step_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Outline")
            .is_some()
    });
    assert!(
        harness
            .query_by_role_and_label(Role::Tree, "Outline")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::Button, "Outline")
        .click();
    harness.run_steps(2);
    assert_eq!(
        entries(&harness),
        [
            ("Chapter 1".to_owned(), Some(true)),
            ("Section 1.1".to_owned(), None),
            ("Chapter 2".to_owned(), None),
        ]
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // The triangle before Chapter 1 hides Section 1.1, and shows it again.
    let chapter = harness
        .get_by_role_and_label(Role::TreeItem, "Chapter 1")
        .rect();
    let triangle = chapter.left_center() + egui::vec2(11.0, 0.0);
    click_at(&mut harness, triangle);
    harness.run_steps(2);
    assert_eq!(
        entries(&harness),
        [
            ("Chapter 1".to_owned(), Some(false)),
            ("Chapter 2".to_owned(), None),
        ]
    );
    click_at(&mut harness, triangle);
    harness.run_steps(2);
    assert_eq!(entries(&harness).len(), 3);

    // A click on an entry's title goes to its page.
    harness
        .get_by_role_and_label(Role::TreeItem, "Section 1.1")
        .click();
    harness.run_steps(2);
    step_until(&mut harness, |harness| {
        shows_page_at_top(harness, "Page 2 of 3")
    });

    // The thumbnails take the outline's place.
    harness
        .get_by_role_and_label(Role::Button, "Thumbnails")
        .click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_role_and_label(Role::Tree, "Outline")
            .is_none()
    );
    harness.get_by_role_and_label(Role::List, "Page thumbnails");
}

#[test]
fn a_pdf_without_an_outline_has_no_outline_button() {
    let fixture = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../app-core/tests/fixtures/pdf/text.pdf"),
    )
    .unwrap();
    let (mut harness, _dirs) = open(&[("text.pdf", fixture)]);
    // Wait until the thread answered more than the outline: a page drew.
    step_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Image, "Page 1 of 3")
            .is_some()
    });
    harness.run_steps(4);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Outline")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Button, "Thumbnails");
}
