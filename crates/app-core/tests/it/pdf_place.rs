//! A PDF tab opens where it was at the next launch: on the same page, as
//! far down it, at the same zoom. The place lives in this device's view
//! state, never in the workspace, and a PDF that lost pages since opens
//! at its last page.

use crate::{
    pdf_links::{build, stream},
    pdf_viewer::pdf,
    support,
};
use std::path::Path;

use app_core::{App, PdfArea, PdfState, PdfView, PdfZoom, TabId};
use support::{Fixture, wait_until};

fn view(app: &App, tab: TabId) -> &PdfView {
    app.pdf(tab).expect("the tab shows a PDF")
}

/// The tab that shows `path`, once its PDF is open, laid out 612 points
/// wide.
fn ready(app: &mut App, path: &str) -> TabId {
    let tab = app
        .tabs()
        .iter()
        .chain(app.side_tabs())
        .find(|tab| tab.file().is_some_and(|file| file.relative_path == path))
        .map(app_core::Tab::id)
        .expect("the PDF's tab is open");
    wait_until(app, "the PDF opens", |app| {
        app.pdf(tab).map(|pdf| pdf.state().clone()) == Some(PdfState::Ready)
    });
    app.size_pdf(tab, 612.0, 1.0, 1.0);
    tab
}

/// Show 400 points of the pages from `top`, or from where the jump the
/// tab asks for lands. Returns the top it showed.
fn show(app: &mut App, tab: TabId, top: f32) -> f32 {
    let pdf = view(app, tab);
    let jump = pdf.jump();
    let width = pdf.content_size()[0];
    let top = jump.map_or(top, |jump| jump.top);
    app.show_pdf_area(
        tab,
        PdfArea {
            left: 0.0,
            top,
            width,
            height: 400.0,
            jump: jump.map_or(0, |jump| jump.seq),
        },
    );
    top
}

/// How far down the page at the top of the view the view's top lies, in
/// the page's own points.
fn down(app: &App, tab: TabId, top: f32) -> f32 {
    let pdf = view(app, tab);
    let page_top = pdf.page_rect(pdf.page_at_top()).unwrap()[1];
    (top - page_top) / pdf.scale()
}

fn view_state(app_data: &Path) -> std::path::PathBuf {
    let workspaces = app_data.join("workspaces");
    let workspace = std::fs::read_dir(&workspaces)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    workspace.join("view-state.json")
}

/// Every file under `folder` whose bytes hold `needle`.
fn files_holding(folder: &Path, needle: &[u8]) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_holding(&path, needle));
        } else if std::fs::read(&path)
            .unwrap_or_default()
            .windows(needle.len())
            .any(|window| window == needle)
        {
            found.push(path);
        }
    }
    found
}

/// Open text.pdf, zoom it to 125%, and scroll 100 points down its page 2.
/// Returns the app, where the tab is.
fn scrolled(fixture: &Fixture) -> App {
    let mut app = fixture.app();
    app.open_file("text.pdf", app_core::OpenAs::Kept);
    let tab = ready(&mut app, "text.pdf");
    show(&mut app, tab, 0.0);
    app.pdf_zoom_in(tab);
    app.pdf_zoom_in(tab);
    show(&mut app, tab, 0.0);
    assert_eq!(view(&app, tab).zoom(), PdfZoom::Scale(1.25));
    app.pdf_go_to(tab, 2);
    let landed = show(&mut app, tab, 0.0);
    let scale = view(&app, tab).scale();
    // A scroll within the page, which saves when Noura quits.
    let top = show(&mut app, tab, landed + app_core::PAGE_GAP + 100.0 * scale);
    assert_eq!(view(&app, tab).page_at_top(), 2);
    assert!((down(&app, tab, top) - 100.0).abs() < 0.01);
    app
}

#[test]
fn a_pdf_tab_opens_at_its_page_place_and_zoom_after_a_relaunch() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let workspace = fixture.root.clone();
    let before = files_holding(&workspace, b"\"down\"");
    drop(scrolled(&fixture));

    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(view_state(fixture.app_data.path())).unwrap())
            .unwrap();
    assert_eq!(
        saved["windows"][0]["tabs"][0]["pdf"],
        serde_json::json!({ "page": 2, "down": 100.0, "zoom": 1.25 }),
        "{saved}"
    );
    assert_eq!(
        files_holding(&workspace, b"\"down\""),
        before,
        "the place stays out of the workspace"
    );

    let mut app = fixture.app();
    let tab = ready(&mut app, "text.pdf");
    assert_eq!(view(&app, tab).zoom(), PdfZoom::Scale(1.25));
    assert_eq!(view(&app, tab).page_at_top(), 2);
    let top = show(&mut app, tab, 0.0);
    assert_eq!(view(&app, tab).page_at_top(), 2);
    assert!((down(&app, tab, top) - 100.0).abs() < 0.01, "{top}");
}

/// The side panel's PDF comes back where it was too, whatever the tab bar
/// shows.
#[test]
fn a_pdf_in_the_side_panel_opens_at_its_page_after_a_relaunch() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    let mut app = fixture.app();
    app.open_file_in_side_panel("text.pdf");
    let tab = ready(&mut app, "text.pdf");
    show(&mut app, tab, 0.0);
    app.pdf_go_to(tab, 2);
    show(&mut app, tab, 0.0);
    assert_eq!(view(&app, tab).page_at_top(), 2);
    app.open_file("text.pdf", app_core::OpenAs::Kept);
    drop(app);

    let mut app = fixture.app();
    let side = app.side_tabs()[0].id();
    wait_until(&mut app, "the PDF opens", |app| {
        app.pdf(side).map(|pdf| pdf.state().clone()) == Some(PdfState::Ready)
    });
    app.size_pdf(side, 612.0, 1.0, 1.0);
    show(&mut app, side, 0.0);

    assert_eq!(view(&app, side).page_at_top(), 2);
}

#[test]
fn a_pdf_that_lost_pages_opens_at_its_last_and_a_place_noura_cant_read_drops_out() {
    let fixture = Fixture::new(&[("text.pdf", &pdf("text.pdf"))]);
    drop(scrolled(&fixture));

    // Another app makes the PDF a single short page while Noura is closed.
    let short = build(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 50] /Contents 4 0 R >>".to_owned(),
        stream(""),
    ]);
    std::fs::write(fixture.root.join("text.pdf"), short).unwrap();
    let mut app = fixture.app();
    let tab = ready(&mut app, "text.pdf");
    show(&mut app, tab, 0.0);
    assert_eq!(view(&app, tab).page_at_top(), 1);
    assert_eq!(view(&app, tab).zoom(), PdfZoom::Scale(1.25));
    drop(app);

    // A place Noura can't read leaves the tab, which opens at the start.
    let path = view_state(fixture.app_data.path());
    let mut saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    saved["windows"][0]["tabs"][0]["pdf"]["zoom"] = "wide".into();
    std::fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    let mut app = fixture.app();
    let tab = ready(&mut app, "text.pdf");
    assert_eq!(view(&app, tab).zoom(), PdfZoom::FitWidth);
    assert_eq!(view(&app, tab).page_at_top(), 1);
    assert!(view(&app, tab).jump().is_none());
}
