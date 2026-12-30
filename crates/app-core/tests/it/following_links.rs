//! Seam 1: following a link in a note. A link to a workspace file opens it
//! the way the file tree does, under the preview-tab rules, or in a new tab
//! that keeps the current one. Web links go to the browser, other schemes
//! do nothing, and a link to a missing note says so and writes nothing.
//! The notice offers Create for a link that names a Markdown note.

use crate::support;
use app_core::{App, LinkedNote, OpenAs};
use support::{Call, FakeSystem, Fixture, notice, open_from_tree};

const FILES: &[(&str, &[u8])] = &[
    ("Inbox.md", b"See [[Plan]].\n"),
    ("Projects/Plan.md", b"Plan in projects\n"),
    ("Projects/Assets/diagram.png", b"png"),
    ("Reading/paper.pdf", b"%PDF"),
    ("Data/table.csv", b"a,b\n"),
    ("Data/archive.zip", b"PK"),
];

/// Each tab's workspace path, with whether it's the preview, in order.
fn tabs(app: &App) -> Vec<(String, bool)> {
    app.tabs()
        .iter()
        .map(|tab| {
            let path = tab.file().map_or("", |file| file.relative_path.as_str());
            (path.to_owned(), tab.is_preview())
        })
        .collect()
}

fn active(app: &App) -> Option<String> {
    app.active_tab()
        .and_then(|tab| tab.file())
        .map(|file| file.relative_path.clone())
}

#[test]
fn a_link_opens_its_target_in_the_preview_tab_as_a_single_click_in_the_tree_does() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();

    // From a preview tab, the target replaces it.
    let tab = open_from_tree(&mut app, "Inbox.md");
    app.follow_note_link(tab, "Plan", OpenAs::Preview);
    assert_eq!(tabs(&app), [("Projects/Plan.md".to_owned(), true)]);
    assert_eq!(active(&app).as_deref(), Some("Projects/Plan.md"));

    // From a kept tab, the target opens in a preview tab beside it.
    app.close_tab(app.active_tab().unwrap().id());
    app.open_file("Inbox.md", OpenAs::Kept);
    let tab = app.active_tab().unwrap().id();
    app.follow_note_link(tab, "Plan", OpenAs::Preview);
    assert_eq!(
        tabs(&app),
        [
            ("Inbox.md".to_owned(), false),
            ("Projects/Plan.md".to_owned(), true),
        ]
    );
    assert_eq!(active(&app).as_deref(), Some("Projects/Plan.md"));
}

/// A link names a note, not a folder, so it still leads there after the
/// note moves.
#[test]
fn a_link_still_opens_its_target_after_the_target_moves_to_another_folder() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");

    std::fs::create_dir(fixture.root.join("Archive")).unwrap();
    std::fs::rename(
        fixture.root.join("Projects/Plan.md"),
        fixture.root.join("Archive/Plan.md"),
    )
    .unwrap();
    app.rescan();

    app.follow_note_link(tab, "Plan", OpenAs::Kept);

    assert_eq!(active(&app).as_deref(), Some("Archive/Plan.md"));
    assert!(notice(&app).is_none());
}

#[test]
fn a_link_opened_in_a_new_tab_keeps_the_current_tab() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();

    let tab = open_from_tree(&mut app, "Inbox.md");
    app.follow_note_link(tab, "Plan", OpenAs::Kept);

    assert_eq!(
        tabs(&app),
        [
            ("Inbox.md".to_owned(), true),
            ("Projects/Plan.md".to_owned(), false),
        ]
    );
    assert_eq!(active(&app).as_deref(), Some("Projects/Plan.md"));
}

/// What the window and the system show after opening a file: the tabs,
/// the active tab and what the system was asked to do, with the
/// workspace folder written as `<workspace>`.
fn outcome(
    app: &App,
    system: &FakeSystem,
    fixture: &Fixture,
) -> (Vec<(String, bool)>, Option<String>, Vec<String>) {
    let roots = [fixture.root.clone(), fixture.root.canonicalize().unwrap()];
    let calls = system
        .calls()
        .iter()
        .map(|call| {
            roots.iter().fold(format!("{call:?}"), |call, root| {
                // The call prints with its backslashes escaped.
                let root = root.display().to_string().escape_debug().to_string();
                call.replace(&root, "<workspace>")
            })
        })
        .collect();
    (tabs(app), active(app), calls)
}

#[test]
fn a_link_to_any_workspace_file_opens_it_the_way_the_tree_does() {
    for (target, path) in [
        ("Plan", "Projects/Plan.md"),
        ("diagram.png", "Projects/Assets/diagram.png"),
        ("Reading/paper.pdf", "Reading/paper.pdf"),
        ("table.csv", "Data/table.csv"),
        ("archive.zip", "Data/archive.zip"),
    ] {
        for how in [OpenAs::Preview, OpenAs::Kept] {
            // A click on the file's row, from the note's preview tab. A
            // file that opens in no tab goes directly to its default app.
            let tree = Fixture::new(FILES);
            let tree_system = FakeSystem::new();
            let mut by_tree = tree.app_with(tree_system.clone());
            open_from_tree(&mut by_tree, "Inbox.md");
            support::select(&mut by_tree, path);
            let row = by_tree.tree().unwrap().focused().unwrap();
            by_tree.click_tree_row(row, how);

            // The link, from the same tab.
            let linked = Fixture::new(FILES);
            let link_system = FakeSystem::new();
            let mut by_link = linked.app_with(link_system.clone());
            let tab = open_from_tree(&mut by_link, "Inbox.md");
            by_link.follow_note_link(tab, target, how);

            assert_eq!(
                outcome(&by_link, &link_system, &linked),
                outcome(&by_tree, &tree_system, &tree),
                "{target:?} as {how:?}"
            );
            // The archive goes to the default app and the note stays.
            let shown = if path == "Data/archive.zip" {
                "Inbox.md"
            } else {
                path
            };
            assert_eq!(active(&by_link).as_deref(), Some(shown), "{target:?}");
        }
    }
}

#[test]
fn web_links_open_in_the_browser_and_other_schemes_do_nothing() {
    let fixture = Fixture::new(FILES);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let tab = open_from_tree(&mut app, "Inbox.md");

    for target in [
        "https://example.com/a?b=c#d",
        "HTTP://example.org",
        "www.example.com/page",
        "mailto:someone@example.com",
        "obsidian://open?vault=x",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "ftp://example.com/file",
    ] {
        for how in [OpenAs::Preview, OpenAs::Kept] {
            app.follow_note_link(tab, target, how);
        }
    }

    assert_eq!(
        system.calls(),
        [
            "https://example.com/a?b=c#d",
            "https://example.com/a?b=c#d",
            "HTTP://example.org",
            "HTTP://example.org",
            "https://www.example.com/page",
            "https://www.example.com/page",
        ]
        .map(|url| Call::OpenUrl(url.to_owned()))
    );
    assert_eq!(tabs(&app), [("Inbox.md".to_owned(), true)]);
    assert_eq!(notice(&app), None);
}

#[test]
fn a_link_leads_somewhere_when_following_it_opens_a_page_or_a_file() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();

    // What the browser opens leads somewhere, in a wikilink too.
    for target in [
        "https://example.com",
        "HTTP://example.org",
        "www.example.com/page",
        "Plan",
        "diagram.png",
    ] {
        assert!(links.leads_somewhere(target), "{target:?}");
    }
    for target in ["Plan B", "mailto:someone@example.com", "obsidian://open"] {
        assert!(!links.leads_somewhere(target), "{target:?}");
    }
}

#[test]
fn a_link_to_a_missing_note_says_so_and_writes_nothing() {
    let fixture = Fixture::new(FILES);
    let system = FakeSystem::new();
    let mut app = fixture.app_with(system.clone());
    let tab = open_from_tree(&mut app, "Inbox.md");
    support::settle(&mut app);
    let before = fixture.snapshot();
    let links = app.note_links(tab).unwrap();

    for (target, name, create) in [
        ("Plan B", "Plan B", Some("Plan B.md")),
        (
            "Ideas/Later%20maybe.md#Top",
            "Ideas/Later maybe.md",
            Some("Ideas/Later maybe.md"),
        ),
        ("Projects", "Projects", Some("Projects.md")),
        ("../Outside/Secret.md", "../Outside/Secret.md", None),
    ] {
        assert_eq!(links.can_create(target), create.is_some(), "{target:?}");
        for how in [OpenAs::Preview, OpenAs::Kept] {
            app.dismiss_notice();
            app.follow_note_link(tab, target, how);
            assert_eq!(
                notice(&app),
                Some((
                    "Couldn't open the link".to_owned(),
                    format!("\u{201c}{name}\u{201d} isn't in this workspace yet."),
                )),
                "{target:?}"
            );
            assert_eq!(offered(&app), create.map(|path| (path.to_owned(), how)));
        }
    }
    support::settle(&mut app);

    assert_eq!(fixture.snapshot(), before);
    assert_eq!(tabs(&app), [("Inbox.md".to_owned(), true)]);
    assert_eq!(system.calls(), []);
}

#[test]
fn a_heading_or_block_the_file_lacks_opens_the_file_and_shows_a_notice() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");

    // A fragment alone leads to the note itself, which is already open.
    for (target, fragment) in [("#Top", "Top"), ("#^block-1", "^block-1")] {
        app.dismiss_notice();
        app.follow_note_link(tab, target, OpenAs::Preview);
        assert_eq!(tabs(&app), [("Inbox.md".to_owned(), true)], "{target:?}");
        assert_eq!(
            notice(&app),
            Some((
                "Section not found".to_owned(),
                format!("\u{201c}{fragment}\u{201d} isn't in this note, so check the link."),
            )),
            "{target:?}"
        );
        assert_eq!(offered(&app), None, "{target:?}");
        assert_eq!(app.take_note_reveal(tab), None, "{target:?}");
    }

    app.dismiss_notice();
    app.follow_note_link(tab, "Plan#^block-1", OpenAs::Preview);
    assert_eq!(tabs(&app), [("Projects/Plan.md".to_owned(), true)]);
    assert_eq!(
        notice(&app),
        Some((
            "Section not found".to_owned(),
            "\u{201c}^block-1\u{201d} isn't in this note, so check the link.".to_owned(),
        ))
    );
    assert_eq!(offered(&app), None);
    assert_eq!(app.take_note_reveal(app.active_tab().unwrap().id()), None);
}

/// The note the notice offers to create, and how it opens.
fn offered(app: &App) -> Option<(String, OpenAs)> {
    app.notice()
        .and_then(|notice| notice.create_note.as_ref())
        .map(|LinkedNote { relative_path, how }| (relative_path.clone(), *how))
}

/// Follow the link to `target` from the note at `from`, then Create.
fn create_from(app: &mut App, from: &str, target: &str, how: OpenAs) {
    let tab = open_from_tree(app, from);
    app.follow_note_link(tab, target, how);
    assert!(offered(app).is_some(), "{target:?} offers Create");
    app.create_linked_note();
}

/// Whether `bytes` are a managed note, as Noura writes a new one.
fn is_new_note(bytes: &[u8]) -> bool {
    matches!(
        local_core::parse_markdown("x.md", bytes),
        local_core::ParsedMarkdown::Managed(object) if object.object_type == "note"
    )
}

#[test]
fn create_makes_a_bare_title_in_the_linking_note_s_folder_and_opens_it() {
    for how in [OpenAs::Preview, OpenAs::Kept] {
        let fixture = Fixture::new(FILES);
        let mut app = fixture.app();

        create_from(&mut app, "Projects/Plan.md", "New idea", how);

        assert!(
            is_new_note(&fixture.read("Projects/New idea.md")),
            "{how:?}"
        );
        assert_eq!(active(&app).as_deref(), Some("Projects/New idea.md"));
        assert_eq!(
            app.active_tab().unwrap().is_preview(),
            how == OpenAs::Preview
        );
        assert_eq!(notice(&app), None);

        // The link leads to the new note once the files are listed again.
        support::settle(&mut app);
        let plan = open_from_tree(&mut app, "Projects/Plan.md");
        let links = app.note_links(plan).unwrap();
        assert_eq!(
            links.resolve("New idea").as_deref(),
            Some("Projects/New idea.md")
        );
    }
}

#[test]
fn create_makes_a_path_link_from_the_top_of_the_workspace_with_its_folders() {
    for (from, target, path) in [
        ("Projects/Plan.md", "Archive/Later", "Archive/Later.md"),
        (
            "Inbox.md",
            "Projects/Sub/Deep idea",
            "Projects/Sub/Deep idea.md",
        ),
        ("Projects/Plan.md", "/Top note", "Top note.md"),
        ("Inbox.md", "Ideas/Later%20maybe.md", "Ideas/Later maybe.md"),
        // A folder that differs only in letter case is the folder there.
        ("Inbox.md", "projects/Idea", "Projects/Idea.md"),
    ] {
        let fixture = Fixture::new(FILES);
        let mut app = fixture.app();

        create_from(&mut app, from, target, OpenAs::Kept);

        assert!(is_new_note(&fixture.read(path)), "{target:?}");
        assert_eq!(active(&app).as_deref(), Some(path), "{target:?}");
        assert!(!fixture.exists("Projects/Archive"), "{target:?}");
    }
}

#[test]
fn a_heading_a_label_or_a_block_in_the_link_is_left_out_of_the_name() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");

    for target in [
        "Idea#Top",
        "Idea|Shown",
        "Idea#^block-1",
        "Idea.md#Top|Shown",
    ] {
        app.follow_note_link(tab, target, OpenAs::Kept);
        assert_eq!(
            offered(&app),
            Some(("Idea.md".to_owned(), OpenAs::Kept)),
            "{target:?}"
        );
    }
    app.create_linked_note();
    assert!(is_new_note(&fixture.read("Idea.md")));
}

#[test]
fn a_link_to_another_kind_of_file_or_out_of_the_workspace_offers_no_create() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    support::settle(&mut app);
    let before = fixture.snapshot();

    for target in [
        "Report.pdf",
        "Data/missing.csv",
        "../Outside/Secret",
        "../Outside/Secret.md",
        "Projects/../../Secret",
        "/../Secret",
        "./Here",
        "Projects//Gap",
        ".noura/Hidden",
        "node_modules/Pkg",
        ".hidden",
        "What? notes",
        "Back\\slash",
        "/",
    ] {
        app.dismiss_notice();
        app.follow_note_link(tab, target, OpenAs::Kept);
        assert!(notice(&app).is_some(), "{target:?} says it's missing");
        assert_eq!(offered(&app), None, "{target:?}");
        // Create with nothing offered does nothing.
        app.create_linked_note();
    }
    support::settle(&mut app);

    assert_eq!(fixture.snapshot(), before);
    assert_eq!(tabs(&app), [("Inbox.md".to_owned(), true)]);
}

#[test]
fn create_says_so_when_another_app_took_the_name_and_keeps_its_file() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    app.follow_note_link(tab, "Plan B", OpenAs::Kept);
    assert!(offered(&app).is_some());

    support::write(&fixture.root, "Plan B.md", b"Theirs\n");
    app.create_linked_note();

    assert_eq!(
        notice(&app),
        Some((
            "Couldn't create the note".to_owned(),
            "Something named \u{201c}Plan B\u{201d} is already at the top of the workspace."
                .to_owned(),
        ))
    );
    assert_eq!(fixture.read("Plan B.md"), b"Theirs\n");
    assert_eq!(tabs(&app), [("Inbox.md".to_owned(), true)]);
}

/// A note another note embeds keeps its links: each opens what it opens in
/// the note itself, with the same checks.
#[test]
fn a_link_in_an_embedded_note_leads_from_that_note() {
    const SOUP: &str = "Kitchen/Soup.md";
    let files: &[(&str, &[u8])] = &[
        ("Week.md", b"![[Soup]]\n"),
        ("Bread.md", b"Rye\n"),
        (SOUP, b"# Soup\n\n## Broth\nBoil.\n"),
        ("Kitchen/Bread.md", b"Sourdough\n\n## Crust\nBrown.\n"),
        ("Kitchen/menu.pdf", b"%PDF"),
    ];
    // What following it leads to: the active file, the part it shows, the
    // notice, the note it offers to create and what the system was asked.
    let follow = |embedded: bool, target: &str| {
        let fixture = Fixture::new(files);
        let system = FakeSystem::new();
        let mut app = fixture.app_with(system.clone());
        let before = fixture.snapshot();
        if embedded {
            open_from_tree(&mut app, "Week.md");
            app.follow_embedded_link(SOUP, target, OpenAs::Kept);
        } else {
            app.open_file(SOUP, OpenAs::Kept);
            let tab = app.active_tab().unwrap().id();
            app.follow_note_link(tab, target, OpenAs::Kept);
        }
        support::settle(&mut app);
        assert_eq!(fixture.snapshot(), before, "{target:?} wrote a file");
        let tab = app.active_tab().unwrap().id();
        let shows = app.take_note_reveal(tab);
        (
            active(&app).unwrap(),
            shows,
            notice(&app),
            offered(&app),
            system.calls(),
        )
    };

    for (target, file) in [
        ("Bread.md", "Kitchen/Bread.md"),
        ("Bread", "Kitchen/Bread.md"),
        ("../Bread.md", "Bread.md"),
        ("Bread#Crust", "Kitchen/Bread.md"),
        ("#Broth", SOUP),
        ("menu.pdf#page=1", "Kitchen/menu.pdf"),
    ] {
        let found = follow(true, target);
        assert_eq!(found.0, file, "{target:?}");
        assert_eq!(
            found.1.is_some(),
            target.contains("#") && !file.ends_with("pdf")
        );
        assert_eq!(found, follow(false, target), "{target:?}");
    }

    // The rest opens no file: `Week.md` stays, as `Soup.md` does itself.
    for target in [
        "https://example.com/soup",
        "www.example.com",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "../../Outside.md",
        "/../Outside.md",
        "Stock",
        "gone.pdf",
    ] {
        let found = follow(true, target);
        let itself = follow(false, target);
        assert_eq!((found.0.as_str(), itself.0.as_str()), ("Week.md", SOUP));
        assert_eq!(
            (found.1, found.2, found.3, found.4),
            (itself.1, itself.2, itself.3, itself.4),
            "{target:?}"
        );
    }
    let calls = |target| follow(true, target).4;
    assert_eq!(
        calls("https://example.com/soup"),
        [Call::OpenUrl("https://example.com/soup".into())]
    );
    assert_eq!(calls("javascript:alert(1)"), []);
    assert_eq!(calls("file:///etc/passwd"), []);
    // A new note goes beside the note that links to it.
    let stock = follow(true, "Stock").3;
    assert_eq!(stock, Some(("Kitchen/Stock.md".into(), OpenAs::Kept)));
    assert_eq!(follow(true, "../../Outside.md").3, None);
}

/// A link to a section its note doesn't have shows a notice without offering
/// to create a file; in an embed, the embedded note also opens at the top.
#[test]
fn a_link_to_a_missing_section_of_its_own_note_shows_a_notice() {
    let fixture = Fixture::new(&[
        ("Week.md", b"![[Soup]]\n"),
        ("Soup.md", b"See [[#Stock]].\n\n## Broth\n"),
    ]);
    let expected = Some((
        "Section not found".to_owned(),
        "\u{201c}Stock\u{201d} isn't in this note, so check the link.".to_owned(),
    ));
    let mut app = fixture.app();
    let soup = open_from_tree(&mut app, "Soup.md");
    app.follow_note_link(soup, "#Stock", OpenAs::Kept);
    support::settle(&mut app);
    assert_eq!(tabs(&app), [("Soup.md".to_owned(), true)]);
    assert_eq!(app.take_note_reveal(soup), None);
    assert_eq!((notice(&app), offered(&app)), (expected.clone(), None));

    let mut app = fixture.app();
    open_from_tree(&mut app, "Week.md");
    app.follow_embedded_link("Soup.md", "#Stock", OpenAs::Kept);
    support::settle(&mut app);
    assert_eq!(active(&app).as_deref(), Some("Soup.md"));
    let soup = app.active_tab().unwrap().id();
    assert_eq!(app.take_note_reveal(soup), None);
    assert_eq!((notice(&app), offered(&app)), (expected, None));
}
