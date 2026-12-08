//! How long a PDF takes to show, from the click that opens it: until it's
//! open, until page 1 shows any pixels, and until the part of page 1 that
//! shows is sharp. Run it on PDFs of your own, separated by colons:
//!
//! ```sh
//! NOURA_PDF_TIMING=paper.pdf:scan.pdf \
//!   cargo test -p app-core --test it pdf_timing::report -- --ignored --nocapture
//! ```
//!
//! The tab is 900 points wide and shows 800 points of the pages on a
//! screen with two pixels a point, at Fit width.

use crate::support;
use std::time::{Duration, Instant};

use app_core::{App, PdfArea, PdfState, TabId};
use support::{Fixture, open_from_tree};

const WIDTH: f32 = 900.0;
const HEIGHT: f32 = 800.0;
const PIXELS_PER_POINT: f32 = 2.0;

/// Poll `app` until `done`, showing the top of the pages each time as a
/// client does each frame. Returns how long it took.
fn until(app: &mut App, tab: TabId, start: Instant, done: impl Fn(&App) -> bool) -> Duration {
    let deadline = start + Duration::from_secs(120);
    loop {
        app.poll();
        if let Some(pdf) = app.pdf(tab)
            && *pdf.state() == PdfState::Ready
        {
            app.size_pdf(tab, WIDTH, PIXELS_PER_POINT, 1.0);
            let width = app.pdf(tab).unwrap().content_size()[0];
            app.show_pdf_area(
                tab,
                PdfArea {
                    left: 0.0,
                    top: 0.0,
                    width,
                    height: HEIGHT,
                    jump: 0,
                },
            );
        }
        if done(app) {
            return start.elapsed();
        }
        assert!(Instant::now() < deadline, "the PDF never showed");
        std::thread::sleep(Duration::from_micros(200));
    }
}

/// Whether page 1's tiles at the tab's density cover the part of it that
/// shows.
fn sharp(app: &App, tab: TabId) -> bool {
    let pdf = app.pdf(tab).unwrap();
    let Some([_, top, _, height]) = pdf.page_rect(1) else {
        return false;
    };
    let density = pdf.density();
    let points = pdf.scale() / density;
    let shown = (HEIGHT - top).min(height) / points;
    let covered: f32 = pdf
        .tiles(1)
        .filter(|tile| tile.key.density() == density && tile.key.column == 0)
        .map(|tile| tile.picture.height as f32)
        .sum();
    covered + 1.0 >= shown
}

#[test]
#[ignore = "measures PDFs named in NOURA_PDF_TIMING"]
fn report() {
    let paths = std::env::var("NOURA_PDF_TIMING").unwrap_or_default();
    for path in paths.split(':').filter(|path| !path.is_empty()) {
        let name = std::path::Path::new(path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let bytes = std::fs::read(path).unwrap();
        let fixture = Fixture::new(&[(&name, &bytes)]);
        let mut app = fixture.app();
        let start = Instant::now();
        let tab = open_from_tree(&mut app, &name);
        let opened = until(&mut app, tab, start, |app| {
            app.pdf(tab)
                .is_some_and(|pdf| *pdf.state() == PdfState::Ready)
        });
        let pixels = until(&mut app, tab, start, |app| {
            app.pdf(tab).unwrap().tiles(1).next().is_some()
        });
        let sharp = until(&mut app, tab, start, |app| sharp(app, tab));
        println!(
            "{name}\topen {:.1} ms\tfirst pixels {:.1} ms\tsharp {:.1} ms",
            opened.as_secs_f64() * 1000.0,
            pixels.as_secs_f64() * 1000.0,
            sharp.as_secs_f64() * 1000.0,
        );
    }
}
