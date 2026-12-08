//! A PDF's outline: the PDF's thread reads it once the PDF opens, its
//! panel shows the entries under no collapsed entry, and a click on one
//! goes where it leads. A hostile outline that loops, nests deep or runs
//! long reads in bounded time and memory.

use crate::{
    pdf_links::{build, stream},
    support,
};

use app_core::{
    App, PdfDestination, PdfLinkTarget, PdfOutlineRow, PdfPageStep, PdfState, PdfView, TabId,
};
use support::{Call, FakeSystem, Fixture, open_from_tree, wait_until};

/// Three blank Letter pages, objects 3, 4 and 5, under the catalog with
/// `catalog` among its entries and the objects `rest` from 6 on.
fn pdf_with(catalog: &str, rest: Vec<String>) -> Vec<u8> {
    let page = || "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 6 0 R >>";
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".to_owned(),
        page().to_owned(),
        page().to_owned(),
        page().to_owned(),
        stream(""),
    ];
    objects.extend(rest);
    build(&objects)
}

/// An outline entry titled `title`, a PDF string as written, with the
/// entries `rest`.
fn entry(title: &str, rest: &str) -> String {
    format!("<< /Title {title} {rest} >>")
}

/// An outline of seven entries: Résumé, in UTF-16, leading to 92 points
/// down page 1; Chapter 1, open, with Section 1.1, named in the tree of
/// names, and Section 1.2 under it; Chapter 2, closed, with Section 2.1
/// under it; a web page; and a script, which leads nowhere.
fn outlined() -> Vec<u8> {
    pdf_with(
        "/Outlines 7 0 R /Names << /Dests 15 0 R >>",
        vec![
            // 7: the outline's root.
            "<< /Type /Outlines /First 8 0 R /Last 14 0 R /Count 5 >>".to_owned(),
            // 8: "Résumé" in UTF-16.
            entry(
                "<FEFF005200E900730075006D00E9>",
                "/Next 9 0 R /Dest [3 0 R /XYZ 0 700 null]",
            ),
            entry(
                "(Chapter 1)",
                "/Next 12 0 R /First 10 0 R /Count 2 /Dest [4 0 R /Fit]",
            ),
            entry("(Section 1.1)", "/Next 11 0 R /Dest (sec11)"),
            // 11: an en dash in PDFDocEncoding.
            entry("(Section 1\\2052)", "/Dest [4 0 R /FitH 400]"),
            entry(
                "(Chapter 2)",
                "/Next 13 0 R /First 16 0 R /Count -1 /Dest [5 0 R /Fit]",
            ),
            entry(
                "(Read online)",
                "/Next 14 0 R /A << /S /URI /URI (https://example.com/) >>",
            ),
            entry("(Run)", "/A << /S /JavaScript /JS (app.alert\\(1\\)) >>"),
            // 15: the tree of names.
            "<< /Names [(sec11) [4 0 R /XYZ 0 600 null]] >>".to_owned(),
            entry("(Section 2.1)", "/A << /S /Named /N /LastPage >>"),
        ],
    )
}

fn open(app: &mut App, path: &str) -> TabId {
    let tab = open_from_tree(app, path);
    wait_until(app, "the PDF opens", |app| {
        app.pdf(tab).map(|pdf| pdf.state().clone()) == Some(PdfState::Ready)
    });
    app.size_pdf(tab, 700.0, 1.0, 1.0);
    app.pdf_actual_size(tab);
    tab
}

fn view(app: &App, tab: TabId) -> &PdfView {
    app.pdf(tab).expect("the tab shows a PDF")
}

/// The titles of the outline's entries that show, each indented two
/// spaces a level, with "+" before a collapsed one and "-" before an
/// expanded one.
fn shown(app: &App, tab: TabId) -> Vec<String> {
    let pdf = view(app, tab);
    pdf.outline_rows()
        .iter()
        .map(|PdfOutlineRow { index, expanded }| {
            let item = &pdf.outline()[*index];
            let mark = match expanded {
                Some(true) => "- ",
                Some(false) => "+ ",
                None => "",
            };
            format!("{}{mark}{}", "  ".repeat(item.depth), item.title)
        })
        .collect()
}

/// Make the jump the tab asks for, and return where it lands.
fn land(app: &mut App, tab: TabId) -> f32 {
    let pdf = view(app, tab);
    let jump = pdf.jump().expect("the tab jumps");
    let width = pdf.content_size()[0];
    app.show_pdf_area(
        tab,
        app_core::PdfArea {
            left: 0.0,
            top: jump.top,
            width,
            height: 300.0,
            jump: jump.seq,
        },
    );
    jump.top
}

#[test]
fn the_outline_lists_its_entries_and_shows_those_under_no_collapsed_entry() {
    let fixture = Fixture::new(&[("outlined.pdf", &outlined())]);
    let mut app = fixture.app();
    let tab = open(&mut app, "outlined.pdf");
    wait_until(&mut app, "the outline is read", |app| {
        !view(app, tab).outline().is_empty()
    });
    let pdf = view(&app, tab);
    let read: Vec<(&str, usize, Option<&PdfLinkTarget>)> = pdf
        .outline()
        .iter()
        .map(|item| (item.title.as_str(), item.depth, item.target.as_ref()))
        .collect();
    let page = |page, down| PdfLinkTarget::Page(PdfDestination { page, down });
    assert_eq!(
        read,
        [
            ("Résumé", 0, Some(&page(1, Some(92.0)))),
            ("Chapter 1", 0, Some(&page(2, None))),
            ("Section 1.1", 1, Some(&page(2, Some(192.0)))),
            ("Section 1–2", 1, Some(&page(2, Some(392.0)))),
            ("Chapter 2", 0, Some(&page(3, None))),
            (
                "Section 2.1",
                1,
                Some(&PdfLinkTarget::Step(PdfPageStep::Last))
            ),
            (
                "Read online",
                0,
                Some(&PdfLinkTarget::Web("https://example.com/".to_owned()))
            ),
            ("Run", 0, None),
        ]
    );

    // The panel shows once you ask, and Chapter 1 opens as the PDF says.
    assert!(!pdf.outline_shown());
    app.pdf_toggle_outline(tab);
    assert!(view(&app, tab).outline_shown());
    assert_eq!(
        shown(&app, tab),
        [
            "Résumé",
            "- Chapter 1",
            "  Section 1.1",
            "  Section 1–2",
            "+ Chapter 2",
            "Read online",
            "Run",
        ]
    );
    app.pdf_toggle_outline_item(tab, 1);
    app.pdf_toggle_outline_item(tab, 4);
    assert_eq!(
        shown(&app, tab),
        [
            "Résumé",
            "+ Chapter 1",
            "- Chapter 2",
            "  Section 2.1",
            "Read online",
            "Run"
        ]
    );
    // An entry with none under it has nothing to show or hide.
    app.pdf_toggle_outline_item(tab, 0);
    app.pdf_toggle_outline_item(tab, 99);
    assert_eq!(shown(&app, tab).len(), 6);

    // The outline and the thumbnails take turns.
    app.pdf_toggle_thumbnails(tab);
    assert!(!view(&app, tab).outline_shown());
    assert!(view(&app, tab).thumbnails_shown());
    app.pdf_toggle_outline(tab);
    assert!(view(&app, tab).outline_shown());
    assert!(!view(&app, tab).thumbnails_shown());
}

#[test]
fn a_click_on_an_entry_goes_where_it_leads() {
    let system = FakeSystem::new();
    let fixture = Fixture::new(&[("outlined.pdf", &outlined())]);
    let mut app = fixture.app_with(system.clone());
    let tab = open(&mut app, "outlined.pdf");
    wait_until(&mut app, "the outline is read", |app| {
        !view(app, tab).outline().is_empty()
    });
    let page_top = |app: &App, page| view(app, tab).page_rect(page).unwrap()[1];

    app.pdf_follow_outline(tab, 2);
    assert_eq!(land(&mut app, tab), page_top(&app, 2) + 192.0);
    assert_eq!(view(&app, tab).page_at_top(), 2);
    app.pdf_follow_outline(tab, 0);
    assert_eq!(land(&mut app, tab), page_top(&app, 1) + 92.0);
    app.pdf_follow_outline(tab, 5);
    land(&mut app, tab);
    assert_eq!(view(&app, tab).page_at_top(), 3);

    let browsed = || {
        system
            .calls()
            .into_iter()
            .filter(|call| matches!(call, Call::OpenUrl(_)))
            .count()
    };
    app.pdf_follow_outline(tab, 6);
    assert_eq!(browsed(), 1);
    assert!(view(&app, tab).jump().is_none());
    // The script and an entry past the end do nothing.
    app.pdf_follow_outline(tab, 7);
    app.pdf_follow_outline(tab, 99);
    assert!(view(&app, tab).jump().is_none());
    assert_eq!(browsed(), 1);
}

#[test]
fn a_pdf_without_an_outline_has_no_panel() {
    let fixture = Fixture::new(&[("plain.pdf", &pdf_with("", Vec::new()))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "plain.pdf");
    app.pdf_toggle_outline(tab);
    // The thread answers with the outline before anything else it's
    // asked, such as a thumbnail.
    app.want_pdf_thumbnail(tab, 1, 1.0);
    wait_until(&mut app, "the thumbnail is drawn", |app| {
        view(app, tab).thumbnail(1).is_some()
    });
    assert!(view(&app, tab).outline().is_empty());
    assert!(!view(&app, tab).outline_shown());
}

#[test]
fn a_hostile_outline_reads_each_entry_once_within_its_caps() {
    // A loops to itself and B back to A, and B holds a chain of entries
    // 40 deep, each under the one before. The root claims a billion.
    let mut rest = vec![
        "<< /Type /Outlines /First 8 0 R /Count 999999999 >>".to_owned(),
        entry(
            "(A)",
            "/Next 9 0 R /First 8 0 R /Count 999999999 /Dest [3 0 R /Fit]",
        ),
        entry("(B)", "/Next 8 0 R /First 10 0 R /Count -999999999"),
    ];
    for level in 0..40 {
        rest.push(entry(
            &format!("(Level {level})"),
            &format!("/First {} 0 R /Count 1", 11 + level),
        ));
    }
    let fixture = Fixture::new(&[("looped.pdf", &pdf_with("/Outlines 7 0 R", rest))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "looped.pdf");
    wait_until(&mut app, "the outline is read", |app| {
        !view(app, tab).outline().is_empty()
    });
    let outline = view(&app, tab).outline();
    let titles: Vec<&str> = outline.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(&titles[..3], ["A", "B", "Level 0"]);
    // Entries nest 32 deep at most: B's chain reads from level 1 to 31.
    assert_eq!(outline.len(), 2 + 31);
    assert_eq!(outline.last().unwrap().depth, 31);

    // Twelve thousand entries side by side: the first ten thousand read.
    let mut rest = vec!["<< /Type /Outlines /First 8 0 R >>".to_owned()];
    for index in 0..12_000 {
        rest.push(entry(
            &format!("({index})"),
            &format!("/Next {} 0 R", 9 + index),
        ));
    }
    let fixture = Fixture::new(&[("long.pdf", &pdf_with("/Outlines 7 0 R", rest))]);
    let mut app = fixture.app();
    let tab = open(&mut app, "long.pdf");
    wait_until(&mut app, "the outline is read", |app| {
        !view(app, tab).outline().is_empty()
    });
    let outline = view(&app, tab).outline();
    assert_eq!(outline.len(), 10_000);
    assert_eq!(outline.last().unwrap().title, "9999");
}
