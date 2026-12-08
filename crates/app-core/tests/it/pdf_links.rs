//! Links inside a PDF: the PDF's thread reads each page's links, a click
//! on one follows it, and links that would launch a file, run a script,
//! open another PDF or leave for anything but a web page do nothing.

use crate::support;

use app_core::{App, PdfDestination, PdfLinkTarget, PdfPageStep, PdfState, PdfView, TabId};
use std::time::{Duration, Instant};
use support::{Call, FakeSystem, Fixture, open_from_tree, wait_until};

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

/// A link annotation over the rectangle `rect` of user space, with the
/// entries `rest`.
fn link(rect: [u32; 4], rest: &str) -> String {
    let [x0, y0, x1, y1] = rect;
    format!("<< /Type /Annot /Subtype /Link /Rect [{x0} {y0} {x1} {y1}] {rest} >>")
}

// Page 1's links, in user space, one under the other.
const EXPLICIT: [u32; 4] = [70, 690, 250, 724];
const BY_NAME: [u32; 4] = [70, 640, 250, 670];
const BY_STRING: [u32; 4] = [70, 590, 250, 620];
const WEB: [u32; 4] = [70, 540, 250, 570];
const GO_TO: [u32; 4] = [70, 490, 250, 520];
const NEXT: [u32; 4] = [70, 440, 250, 470];
const SCRIPT: [u32; 4] = [70, 390, 250, 420];
const LAUNCH: [u32; 4] = [70, 340, 250, 370];
const OTHER_PDF: [u32; 4] = [70, 290, 250, 320];
const FILE: [u32; 4] = [70, 240, 250, 270];
const MAIL: [u32; 4] = [70, 190, 250, 220];
const QUADS: [u32; 4] = [300, 600, 500, 700];
const HIDDEN: [u32; 4] = [300, 400, 500, 500];
const SCRIPT_ADDRESS: [u32; 4] = [300, 300, 500, 350];

/// Three Letter pages. Page 1 holds "Chapter two" under a link to a place
/// on page 2, and links of every kind below it; page 2 holds "Second
/// page."; page 3 turns a quarter clockwise and holds "Turned" under a
/// link back to page 1.
fn linked_pdf() -> Vec<u8> {
    let text = |words: &str| stream(&format!("BT /F1 24 Tf 72 700 Td ({words}) Tj ET"));
    let page = |contents: u32, annots: &str, rest: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] {rest} \
             /Resources << /Font << /F1 3 0 R >> >> /Contents {contents} 0 R /Annots [{annots}] >>"
        )
    };
    let objects =
        vec![
        // 1: the catalog, with a dictionary of named destinations and a
        // tree of them.
        "<< /Type /Catalog /Pages 2 0 R /Dests 20 0 R /Names << /Dests 21 0 R >> >>".to_owned(),
        "<< /Type /Pages /Kids [4 0 R 6 0 R 8 0 R] /Count 3 >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        // 4, 5: page 1.
        page(
            5,
            "10 0 R 11 0 R 12 0 R 13 0 R 14 0 R 15 0 R 16 0 R 17 0 R 18 0 R 19 0 R \
             23 0 R 24 0 R 25 0 R 26 0 R",
            "",
        ),
        text("Chapter two"),
        // 6, 7: page 2.
        page(7, "", ""),
        text("Second page."),
        // 8, 9: page 3, turned.
        page(9, "27 0 R", "/Rotate 90"),
        text("Turned"),
        // 10 to 19: page 1's links.
        link(EXPLICIT, "/Dest [6 0 R /XYZ 0 500 null]"),
        link(BY_NAME, "/Dest /Chapter3"),
        link(BY_STRING, "/Dest (intro)"),
        link(WEB, "/A << /S /URI /URI (https://example.com/paper) >>"),
        link(GO_TO, "/A << /S /GoTo /D [4 0 R /FitBH 100] >>"),
        link(NEXT, "/A << /S /Named /N /NextPage >>"),
        link(SCRIPT, "/A << /S /JavaScript /JS (app.alert\\(1\\)) >>"),
        link(LAUNCH, "/A << /S /Launch /F (calc.exe) >>"),
        link(OTHER_PDF, "/A << /S /GoToR /F (other.pdf) /D [0 /Fit] >>"),
        link(FILE, "/A << /S /URI /URI (file:///etc/passwd) >>"),
        // 20: the dictionary of named destinations.
        "<< /Chapter3 [8 0 R /Fit] >>".to_owned(),
        // 21, 22: the tree of named destinations, whose root lists itself.
        "<< /Kids [22 0 R 21 0 R] >>".to_owned(),
        "<< /Limits [(a) (z)] /Names [(intro) << /D [6 0 R /FitH 300] >> (zebra) [4 0 R /Fit]] >>"
            .to_owned(),
        // 23 to 26: more of page 1's links.
        link(MAIL, "/A << /S /URI /URI (mailto:someone@example.com) >>"),
        link(
            QUADS,
            "/QuadPoints [300 700 500 700 300 680 500 680] /A << /S /Named /N /LastPage >>",
        ),
        link(HIDDEN, "/F 2 /A << /S /Named /N /LastPage >>"),
        link(SCRIPT_ADDRESS, "/A << /S /URI /URI (javascript:alert\\(1\\)) >>"),
        // 27: page 3's link, over "Turned".
        link([70, 690, 160, 724], "/Dest [4 0 R /Fit]"),
    ];
    build(&objects)
}

/// Open the PDF at `path` from the tree, wait until it shows, lay it out
/// at its own size in a tab 900 points wide, show every page, and wait
/// until the thread read the links of page `page`.
fn open(app: &mut App, path: &str, page: usize) -> TabId {
    let tab = open_from_tree(app, path);
    wait_until(app, "the PDF opens", |app| {
        app.pdf(tab).map(|pdf| pdf.state().clone()) == Some(PdfState::Ready)
    });
    app.size_pdf(tab, 900.0, 1.0, 1.0);
    app.pdf_actual_size(tab);
    show(app, tab, 0.0);
    wait_until(app, "the links are read", |app| {
        !view(app, tab).links(page).is_empty()
    });
    tab
}

/// Show 3,000 points of the pages from `top`, or from where the jump the
/// tab asks for lands.
fn show(app: &mut App, tab: TabId, top: f32) {
    let pdf = view(app, tab);
    let jump = pdf.jump();
    let width = pdf.content_size()[0];
    app.show_pdf_area(
        tab,
        app_core::PdfArea {
            left: 0.0,
            top: jump.map_or(top, |jump| jump.top),
            width,
            height: 3000.0,
            jump: jump.map_or(0, |jump| jump.seq),
        },
    );
}

fn view(app: &App, tab: TabId) -> &PdfView {
    app.pdf(tab).expect("the tab shows a PDF")
}

/// The point `[x, y]` of the page `page`, in its own points from its
/// top-left corner as it draws, in points of the laid-out pages.
fn at(app: &App, tab: TabId, page: usize, [x, y]: [f32; 2]) -> [f32; 2] {
    let pdf = view(app, tab);
    let [left, top, _, _] = pdf.page_rect(page).unwrap();
    [left + x * pdf.scale(), top + y * pdf.scale()]
}

/// The middle of the user-space rectangle `rect` of an upright Letter
/// page, in its points from its top-left corner.
fn middle([x0, y0, x1, y1]: [u32; 4]) -> [f32; 2] {
    [(x0 + x1) as f32 / 2.0, 792.0 - (y0 + y1) as f32 / 2.0]
}

/// A click on page 1 at `point`, in its own points: a press and a release
/// without a drag.
fn click(app: &mut App, tab: TabId, point: [f32; 2], now: Instant) {
    let place = at(app, tab, 1, point);
    app.pdf_press(tab, place, false, now);
    app.pdf_click(tab);
}

fn browsed(system: &FakeSystem) -> Vec<String> {
    system
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::OpenUrl(url) => Some(url),
            _ => None,
        })
        .collect()
}

/// Where the newest jump the tab asks for lands, in points down the
/// laid-out pages, once the client made it.
fn land(app: &mut App, tab: TabId) -> f32 {
    let jump = view(app, tab).jump().expect("the tab jumps");
    show(app, tab, 0.0);
    jump.top
}

#[test]
fn each_page_lists_the_links_noura_follows_where_they_draw() {
    let fixture = Fixture::new(&[("linked.pdf", &linked_pdf())]);
    let mut app = fixture.app();
    let tab = open(&mut app, "linked.pdf", 1);
    let pdf = view(&app, tab);

    let targets: Vec<&PdfLinkTarget> = pdf.links(1).iter().map(|link| &link.target).collect();
    assert_eq!(
        targets,
        [
            &PdfLinkTarget::Page(PdfDestination {
                page: 2,
                down: Some(292.0)
            }),
            &PdfLinkTarget::Page(PdfDestination {
                page: 3,
                down: None
            }),
            &PdfLinkTarget::Page(PdfDestination {
                page: 2,
                down: Some(492.0)
            }),
            &PdfLinkTarget::Web("https://example.com/paper".to_owned()),
            &PdfLinkTarget::Page(PdfDestination {
                page: 1,
                down: Some(692.0)
            }),
            &PdfLinkTarget::Step(PdfPageStep::Next),
            &PdfLinkTarget::Step(PdfPageStep::Last),
        ],
        "scripts, launches, other PDFs, files, mail, script addresses and hidden links are left out"
    );
    // The first link's rectangle, flipped to run down from the page's top.
    assert_eq!(pdf.links(1)[0].rect, [70.0, 68.0, 180.0, 34.0]);
    assert!(pdf.links(2).is_empty());

    // Its edges count; a hair past them doesn't.
    let on = |point: [f32; 2]| pdf.link_at(at(&app, tab, 1, point)).is_some();
    for edge in [[70.0, 68.0], [250.0, 102.0], [70.0, 102.0], [160.0, 68.0]] {
        assert!(on(edge), "{edge:?}");
    }
    for past in [[69.9, 80.0], [250.1, 80.0], [160.0, 67.9], [160.0, 102.1]] {
        assert!(!on(past), "{past:?}");
    }
    // Where ignored links lie, no link is.
    for ignored in [
        SCRIPT,
        LAUNCH,
        OTHER_PDF,
        FILE,
        MAIL,
        HIDDEN,
        SCRIPT_ADDRESS,
    ] {
        assert!(!on(middle(ignored)), "{ignored:?}");
    }
    // A link with quads covers them and not the rest of its rectangle.
    assert!(on([400.0, 100.0]), "in the quad, 92 to 112 points down");
    assert!(!on([400.0, 150.0]), "in the rectangle, below the quad");
    // Off the page, beside a link that reaches its edge, no link is.
    assert!(pdf.link_at([-5.0, 80.0]).is_none());
}

#[test]
fn a_click_on_a_link_goes_where_it_leads_and_a_web_link_opens_in_the_browser() {
    let system = FakeSystem::new();
    let fixture = Fixture::new(&[("linked.pdf", &linked_pdf())]);
    let mut app = fixture.app_with(system.clone());
    let tab = open(&mut app, "linked.pdf", 1);
    let page_top = |app: &App, page: usize| view(app, tab).page_rect(page).unwrap()[1];
    let mut now = Instant::now();
    let mut next = || {
        now += Duration::from_secs(2);
        now
    };

    // XYZ: the place lands at the top of the view.
    click(&mut app, tab, middle(EXPLICIT), next());
    assert_eq!(land(&mut app, tab), page_top(&app, 2) + 292.0);
    assert_eq!(view(&app, tab).page(), 2);

    // A name in the catalog's dictionary: Fit, so the page's top.
    click(&mut app, tab, middle(BY_NAME), next());
    let top = land(&mut app, tab);
    assert_eq!(top, page_top(&app, 3) - app_core::PAGE_GAP);
    assert_eq!(view(&app, tab).page(), 3);

    // A string in the tree of names, which lists itself: FitH.
    click(&mut app, tab, middle(BY_STRING), next());
    assert_eq!(land(&mut app, tab), page_top(&app, 2) + 492.0);

    // A GoTo action: FitBH.
    click(&mut app, tab, middle(GO_TO), next());
    assert_eq!(land(&mut app, tab), page_top(&app, 1) + 692.0);
    assert_eq!(view(&app, tab).page(), 1);

    // Next page, from page 1; Last page, through the quad.
    click(&mut app, tab, middle(NEXT), next());
    land(&mut app, tab);
    assert_eq!(view(&app, tab).page(), 2);
    app.pdf_go_to(tab, 1);
    land(&mut app, tab);
    click(&mut app, tab, [400.0, 100.0], next());
    land(&mut app, tab);
    assert_eq!(view(&app, tab).page(), 3);

    // The web link opens in the browser and leaves the pages alone.
    app.pdf_go_to(tab, 1);
    land(&mut app, tab);
    assert!(browsed(&system).is_empty());
    click(&mut app, tab, middle(WEB), next());
    assert_eq!(browsed(&system), ["https://example.com/paper"]);
    assert!(view(&app, tab).jump().is_none());

    // A screen reader follows a link by its place in the page's list.
    app.pdf_follow_link(tab, 1, 3);
    assert_eq!(browsed(&system).len(), 2);
    app.pdf_follow_link(tab, 1, 0);
    assert_eq!(land(&mut app, tab), page_top(&app, 2) + 292.0);
    app.pdf_follow_link(tab, 1, 99);
    assert!(view(&app, tab).jump().is_none());
}

#[test]
fn ignored_links_and_clicks_that_miss_or_extend_open_nothing() {
    let system = FakeSystem::new();
    let fixture = Fixture::new(&[("linked.pdf", &linked_pdf())]);
    let mut app = fixture.app_with(system.clone());
    let tab = open(&mut app, "linked.pdf", 1);
    let mut now = Instant::now();
    for ignored in [
        SCRIPT,
        LAUNCH,
        OTHER_PDF,
        FILE,
        MAIL,
        HIDDEN,
        SCRIPT_ADDRESS,
    ] {
        now += Duration::from_secs(2);
        click(&mut app, tab, middle(ignored), now);
        assert!(view(&app, tab).jump().is_none(), "{ignored:?}");
    }
    // Off every link.
    click(&mut app, tab, [400.0, 700.0], now + Duration::from_secs(2));
    assert!(view(&app, tab).jump().is_none());
    // A click without a press before it.
    app.pdf_click(tab);
    // Shift extends a selection and follows nothing.
    let place = at(&app, tab, 1, middle(WEB));
    app.pdf_press(tab, place, true, now + Duration::from_secs(4));
    app.pdf_click(tab);
    assert!(view(&app, tab).jump().is_none());
    assert!(browsed(&system).is_empty());
}

#[test]
fn a_link_on_a_turned_page_covers_the_text_under_it() {
    let fixture = Fixture::new(&[("linked.pdf", &linked_pdf())]);
    let mut app = fixture.app();
    let tab = open(&mut app, "linked.pdf", 3);
    let pdf = view(&app, tab);
    assert_eq!(pdf.page_size(3), Some([792.0, 612.0]));
    let [_, _, width, height] = pdf.links(3)[0].rect;
    assert_eq!([width, height], [34.0, 90.0], "the page turns its link too");

    // Wait for the page's text, then check that every point over it lies
    // on the link, and that the link reaches no further than it should.
    let grid = || (0..396).flat_map(|x| (0..306).map(move |y| [x as f32 * 2.0, y as f32 * 2.0]));
    wait_until(&mut app, "the turned page's text is read", |app| {
        grid().any(|point| view(app, tab).over_text(at(app, tab, 3, point)))
    });
    let pdf = view(&app, tab);
    let mut over = 0;
    for [x, y] in grid() {
        {
            let place = at(&app, tab, 3, [x, y]);
            if pdf.over_text(place) {
                over += 1;
                assert!(pdf.link_at(place).is_some(), "{x}, {y}");
            }
        }
    }
    assert!(over > 50, "the text covers some of the page: {over}");
    let [left, top, width, height] = pdf.links(3)[0].rect;
    assert!(
        pdf.link_at(at(&app, tab, 3, [left + width + 1.0, top + 1.0]))
            .is_none()
    );
    assert!(
        pdf.link_at(at(&app, tab, 3, [left + 1.0, top + height + 1.0]))
            .is_none()
    );
}
