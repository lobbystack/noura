//! Seam 1: what typing `[[` in a note suggests. Workspace files that match
//! what you typed, Markdown files by name without `.md` and other files by
//! their whole name, with the folder shown and the path inserted when two
//! files share a name.

use crate::support;
use app_core::{App, LinkSuggestion};
use support::{Fixture, open_from_tree};

const FILES: &[(&str, &[u8])] = &[
    ("Inbox.md", b"# Inbox\n"),
    ("Plan.md", b"Plan at the top\n"),
    ("Projects/Plan.md", b"Plan in projects\n"),
    ("Archive/plan.md", b"Plan in the archive\n"),
    ("Projects/Assets/diagram.png", b"png"),
    ("Reading/paper.pdf", b"%PDF"),
    ("Reading/Old notes.md", b"Old\n"),
];

/// What typing `typed` after `[[` in the note at `source` suggests, as
/// (name, folder shown, text inserted).
fn suggest(app: &mut App, source: &str, typed: &str) -> Vec<(String, Option<String>, String)> {
    let tab = open_from_tree(app, source);
    app.note_links(tab)
        .expect("the note is open")
        .suggest(typed, "", || {})
        .into_iter()
        .map(
            |LinkSuggestion {
                 name, folder, link, ..
             }| (name, folder, link),
        )
        .collect()
}

fn entry(name: &str, folder: Option<&str>, link: &str) -> (String, Option<String>, String) {
    (name.to_owned(), folder.map(str::to_owned), link.to_owned())
}

#[test]
fn files_are_listed_by_name_and_shared_names_show_their_folder() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();

    assert_eq!(
        suggest(&mut app, "Reading/Old notes.md", ""),
        [
            entry("diagram.png", None, "diagram.png"),
            entry("Inbox", None, "Inbox"),
            entry("Old notes", None, "Old notes"),
            entry("paper.pdf", None, "paper.pdf"),
            entry("plan", Some("Archive"), "Archive/plan"),
            entry("Plan", Some(""), "Plan"),
            entry("Plan", Some("Projects"), "Projects/Plan"),
        ]
    );
}

#[test]
fn the_list_narrows_as_you_type() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();

    let names = |found: Vec<(String, Option<String>, String)>| -> Vec<String> {
        found.into_iter().map(|(_, _, link)| link).collect()
    };
    assert_eq!(
        names(suggest(&mut app, "Inbox.md", "p")),
        [
            "Archive/plan",
            "Plan",
            "Projects/Plan",
            "paper.pdf",
            "diagram.png",
        ]
    );
    assert_eq!(
        names(suggest(&mut app, "Inbox.md", "pla")),
        ["Archive/plan", "Plan", "Projects/Plan"]
    );
    assert_eq!(
        names(suggest(&mut app, "Inbox.md", "diag")),
        ["diagram.png"]
    );
    assert_eq!(
        names(suggest(&mut app, "Inbox.md", "zzz")),
        Vec::<String>::new()
    );
}

#[test]
fn every_suggestion_links_to_its_own_file() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();

    for source in ["Inbox.md", "Projects/Plan.md", "Reading/Old notes.md"] {
        let tab = open_from_tree(&mut app, source);
        let links = app.note_links(tab).unwrap();
        let suggested = links.suggest("", "", || {});
        assert_eq!(suggested.len(), FILES.len(), "{source}");
        let mut led_to: Vec<String> = suggested
            .iter()
            .map(|suggestion| links.resolve(&suggestion.link).expect("it resolves"))
            .collect();
        led_to.sort();
        let mut files: Vec<String> = FILES.iter().map(|(path, _)| (*path).to_owned()).collect();
        files.sort();
        assert_eq!(led_to, files, "from {source}");
    }
}

#[test]
fn a_name_that_leads_to_another_file_links_by_its_whole_path() {
    let fixture = Fixture::new(&[
        ("Inbox.md", b"# Inbox\n"),
        ("Reading/Report.pdf", b"%PDF"),
        ("Reading/Report.pdf.md", b"Notes on the report\n"),
        ("Drafts/Plan.md", b"Plan\n"),
        ("Drafts/Plan.md.md", b"Odd name\n"),
    ]);
    let mut app = fixture.app();

    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    let mut found: Vec<(String, String)> = links
        .suggest("", "", || {})
        .into_iter()
        .map(|suggestion| {
            let led_to = links.resolve(&suggestion.link).expect("it resolves");
            (suggestion.link, led_to)
        })
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            ("Drafts/Plan.md.md", "Drafts/Plan.md.md"),
            ("Inbox", "Inbox.md"),
            ("Plan", "Drafts/Plan.md"),
            ("Reading/Report.pdf", "Reading/Report.pdf"),
            ("Reading/Report.pdf.md", "Reading/Report.pdf.md"),
        ]
        .map(|(link, file)| (link.to_owned(), file.to_owned()))
    );
}

const GARDEN: &str = "# Garden\nIntro.\n\n## Beds\n\n### Raised beds\n\n## Paths\n\n\
## beds\n\n## Bed linen\n\n## C# [tips]\n\n```\n# Not a heading\n```\n";

/// What `[[typed` suggests in `links`, as (name, text inserted), once the
/// headings `typed` asks for are read: the list may be empty until then.
fn headings(links: &app_core::NoteLinks, typed: &str, text: &str) -> Vec<(String, String)> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        let found: Vec<(String, String)> = links
            .suggest(typed, text, || {})
            .into_iter()
            .map(|suggestion| (suggestion.name, suggestion.link))
            .collect();
        if !found.is_empty() || std::time::Instant::now() > deadline {
            return found;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn pairs(found: &[(&str, &str)]) -> Vec<(String, String)> {
    found
        .iter()
        .map(|(name, link)| ((*name).to_owned(), (*link).to_owned()))
        .collect()
}

#[test]
fn after_a_hash_another_note_s_headings_are_suggested_in_order() {
    let fixture = Fixture::new(&[("Inbox.md", b"# Inbox\n"), ("Garden.md", GARDEN.as_bytes())]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    let before = fixture.snapshot();

    // The headings arrive from a read on another thread, which says when
    // it ends.
    let (sender, receiver) = std::sync::mpsc::channel();
    let first = links.suggest("Garden#", "", move || sender.send(()).unwrap());
    assert_eq!(first, []);
    receiver
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the read ends");

    // A heading that repeats another's text shows once. A heading's `#`
    // and brackets go in the link as spaces.
    assert_eq!(
        headings(&links, "garden#", ""),
        pairs(&[
            ("Garden", "Garden#Garden"),
            ("Beds", "Garden#Beds"),
            ("Raised beds", "Garden#Raised beds"),
            ("Paths", "Garden#Paths"),
            ("Bed linen", "Garden#Bed linen"),
            ("C# [tips]", "Garden#C tips"),
        ])
    );
    for (_, link) in headings(&links, "Garden#", "") {
        let fragment = link.split_once('#').unwrap().1;
        assert!(
            workspace_format::links::fragment_range(GARDEN, fragment).is_some(),
            "{link:?} names its heading"
        );
    }
    assert_eq!(fixture.snapshot(), before, "suggesting writes nothing");
}

#[test]
fn headings_narrow_as_you_type_best_match_first() {
    let fixture = Fixture::new(&[("Inbox.md", b"# Inbox\n"), ("Garden.md", GARDEN.as_bytes())]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    let names = |typed: &str| -> Vec<String> {
        headings(&links, typed, "")
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };

    assert_eq!(names("Garden#bed"), ["Beds", "Bed linen", "Raised beds"]);
    assert_eq!(names("Garden#beds"), ["Beds", "Raised beds"]);
    assert_eq!(names("Garden#raised"), ["Raised beds"]);
    assert_eq!(links.suggest("Garden#zzz", "", || {}), []);
}

#[test]
fn at_most_ten_headings_are_suggested() {
    let steps: String = (1..=15).map(|step| format!("## Step {step}\n\n")).collect();
    let fixture = Fixture::new(&[("Inbox.md", b"# Inbox\n"), ("Steps.md", steps.as_bytes())]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();

    let all = headings(&links, "Steps#", "");
    assert_eq!(all.len(), app_core::LINK_SUGGESTION_LIMIT);
    assert_eq!(all[0], ("Step 1".to_owned(), "Steps#Step 1".to_owned()));
    assert_eq!(all[9].0, "Step 10");

    let ranked: Vec<String> = headings(&links, "Steps#step 1", "")
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        ranked,
        [
            "Step 1", "Step 10", "Step 11", "Step 12", "Step 13", "Step 14", "Step 15"
        ]
    );
}

#[test]
fn a_hash_alone_or_a_link_to_the_note_itself_suggests_the_headings_you_see() {
    let fixture = Fixture::new(&[("Inbox.md", b"# Inbox\n"), ("Garden.md", GARDEN.as_bytes())]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    // The editor's text, typed and not saved yet.
    let text = "# Inbox\n\n## Beds today\n\n## Bees\n";

    assert_eq!(
        headings(&links, "#be", text),
        pairs(&[("Bees", "#Bees"), ("Beds today", "#Beds today")])
    );
    assert_eq!(
        headings(&links, "Inbox#be", text),
        pairs(&[("Bees", "Inbox#Bees"), ("Beds today", "Inbox#Beds today")])
    );
    assert_eq!(links.suggest("#", "No headings\n", || {}), []);
}

#[test]
fn a_shared_title_suggests_headings_under_the_path_link() {
    let fixture = Fixture::new(&[
        ("Inbox.md", b"# Inbox\n"),
        ("Plan.md", b"## Top goals\n"),
        ("Projects/Plan.md", b"## Project goals\n"),
    ]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();

    assert_eq!(
        headings(&links, "Projects/Plan#", ""),
        pairs(&[("Project goals", "Projects/Plan#Project goals")])
    );
    assert_eq!(
        headings(&links, "Plan#", ""),
        pairs(&[("Top goals", "Plan#Top goals")])
    );
}

#[test]
fn a_hash_after_a_missing_note_or_a_file_that_is_no_note_suggests_nothing() {
    let fixture = Fixture::new(FILES);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();

    for typed in ["Nowhere#", "paper.pdf#", "diagram.png#a"] {
        assert_eq!(links.suggest(typed, "# Inbox\n", || {}), [], "{typed:?}");
    }
}

#[test]
fn another_note_s_headings_are_read_again_once_it_changes() {
    let fixture = Fixture::new(&[("Inbox.md", b"# Inbox\n"), ("Garden.md", b"## Beds\n")]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    let old = pairs(&[("Beds", "Garden#Beds")]);
    assert_eq!(headings(&links, "Garden#", ""), old);

    support::write(&fixture.root, "Garden.md", b"## Beds\n\n## Paths\n");
    app.rescan();
    support::settle(&mut app);
    // The old headings show until the new read ends.
    let (sender, receiver) = std::sync::mpsc::channel();
    let shown: Vec<(String, String)> = links
        .suggest("Garden#", "", move || sender.send(()).unwrap())
        .into_iter()
        .map(|suggestion| (suggestion.name, suggestion.link))
        .collect();
    assert_eq!(shown, old);
    receiver
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the note is read again");

    assert_eq!(
        headings(&links, "Garden#", ""),
        pairs(&[("Beds", "Garden#Beds"), ("Paths", "Garden#Paths")])
    );
}

/// Wait for the read of the workspace's aliases that the first suggestion
/// starts, so later suggestions hold them.
fn read_aliases(links: &app_core::NoteLinks) {
    let (sender, receiver) = std::sync::mpsc::channel();
    links.suggest("", "", move || sender.send(()).unwrap());
    receiver
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the aliases are read");
}

/// What `[[typed` suggests, as (name, alias of, folder, text inserted).
fn with_aliases(
    links: &app_core::NoteLinks,
    typed: &str,
) -> Vec<(String, Option<String>, Option<String>, String)> {
    links
        .suggest(typed, "", || {})
        .into_iter()
        .map(|found| (found.name, found.alias_of, found.folder, found.link))
        .collect()
}

fn alias(
    name: &str,
    of: Option<&str>,
    folder: Option<&str>,
    link: &str,
) -> (String, Option<String>, Option<String>, String) {
    (
        name.to_owned(),
        of.map(str::to_owned),
        folder.map(str::to_owned),
        link.to_owned(),
    )
}

const ALIASED: &str = "---\naliases:\n  - Backyard\n  - Yard work\n  - garden\n---\n# Garden\n";

#[test]
fn a_note_s_aliases_are_suggested_beside_its_name() {
    let managed = support::note("01jbcdefghjkmnpqrstvwxyz0a", "# Roadmap\n");
    let managed = String::from_utf8(managed)
        .unwrap()
        .replace("color: green\n", "aliases: [Next steps]\n");
    let fixture = Fixture::new(&[
        ("Inbox.md", b"# Inbox\n"),
        ("Garden.md", ALIASED.as_bytes()),
        ("Roadmap.md", managed.as_bytes()),
    ]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    let before = fixture.snapshot();
    read_aliases(&links);

    // An alias that repeats the note's own name isn't offered.
    assert_eq!(
        with_aliases(&links, "yard"),
        [
            alias("Yard work", Some("Garden"), None, "Garden|Yard work"),
            alias("Backyard", Some("Garden"), None, "Garden|Backyard"),
        ]
    );
    assert_eq!(
        with_aliases(&links, "next"),
        [alias(
            "Next steps",
            Some("Roadmap"),
            None,
            "Roadmap|Next steps"
        )]
    );
    // Nothing typed lists files and aliases by name.
    assert_eq!(
        with_aliases(&links, "")
            .into_iter()
            .map(|(name, ..)| name)
            .collect::<Vec<_>>(),
        [
            "Backyard",
            "Garden",
            "Inbox",
            "Next steps",
            "Roadmap",
            "Yard work"
        ]
    );
    // Each alias's link leads to its note.
    for (_, _, _, link) in with_aliases(&links, "") {
        assert!(links.resolve(&link).is_some(), "{link:?}");
    }
    assert_eq!(fixture.snapshot(), before, "suggesting writes nothing");
}

#[test]
fn an_alias_of_a_shared_title_links_by_path() {
    let fixture = Fixture::new(&[
        ("Inbox.md", b"# Inbox\n"),
        ("Garden.md", b"# Garden at the top\n"),
        ("Home/Garden.md", ALIASED.as_bytes()),
    ]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    read_aliases(&links);

    let found = with_aliases(&links, "backyard");
    assert_eq!(
        found,
        [alias(
            "Backyard",
            Some("Garden"),
            Some("Home"),
            "Home/Garden|Backyard"
        )]
    );
    assert_eq!(
        links.resolve(&found[0].3).as_deref(),
        Some("Home/Garden.md")
    );
}

#[test]
fn a_file_comes_before_an_alias_that_matches_as_well() {
    let fixture = Fixture::new(&[
        ("Inbox.md", b"# Inbox\n"),
        ("Garden.md", ALIASED.as_bytes()),
        ("Backyard.md", b"# Backyard\n"),
        ("Back porch.md", b"# Porch\n"),
    ]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    read_aliases(&links);

    assert_eq!(
        with_aliases(&links, "backyard"),
        [
            alias("Backyard", None, None, "Backyard"),
            alias("Backyard", Some("Garden"), None, "Garden|Backyard"),
        ]
    );
    let names: Vec<String> = with_aliases(&links, "back")
        .into_iter()
        .map(|(name, of, ..)| format!("{name} {of:?}"))
        .collect();
    assert_eq!(
        names,
        [
            "Backyard None",
            "Backyard Some(\"Garden\")",
            "Back porch None",
        ]
    );
}

#[test]
fn an_alias_that_would_break_its_link_is_not_offered() {
    let garden = "---\naliases:\n  - \"Yard [old]\"\n  - \"Yard]\"\n  - \"Yard|lot\"\n  - \"Yard [[x]]\"\n  - Yard work\n---\n# Garden\n";
    let fixture = Fixture::new(&[("Inbox.md", b"# Inbox\n"), ("Garden.md", garden.as_bytes())]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    read_aliases(&links);

    assert_eq!(
        with_aliases(&links, "yard"),
        [alias("Yard work", Some("Garden"), None, "Garden|Yard work")]
    );
}

#[test]
fn aliases_are_read_again_with_the_next_listing() {
    let fixture = Fixture::new(&[
        ("Inbox.md", b"# Inbox\n"),
        ("Garden.md", ALIASED.as_bytes()),
    ]);
    let mut app = fixture.app();
    let tab = open_from_tree(&mut app, "Inbox.md");
    let links = app.note_links(tab).unwrap();
    read_aliases(&links);
    assert_eq!(with_aliases(&links, "lawn"), []);

    support::write(
        &fixture.root,
        "Garden.md",
        ALIASED.replace("Backyard", "Lawn").as_bytes(),
    );
    app.rescan();
    support::settle(&mut app);
    read_aliases(&links);

    assert_eq!(
        with_aliases(&links, "lawn"),
        [alias("Lawn", Some("Garden"), None, "Garden|Lawn")]
    );
    assert_eq!(with_aliases(&links, "backyard"), []);
}
