//! Seam 2: the Lockbook behaviors that changed files or departed from
//! today's preview are gone. Setext headings are headings, `__` is strong,
//! pastes keep non-breaking spaces, and no command writes a fold marker.

use editor_core::MdDoc;
use editor_core::constructs::{Construct, ConstructKind};
use editor_core::input::{Event, Location, NoLayout, Region};
use editor_core::offset_types::Grapheme;

fn constructs(text: &str) -> Vec<Construct> {
    MdDoc::new(text).constructs()
}

/// The source text of `range` in an ASCII note.
fn source(text: &str, range: (Grapheme, Grapheme)) -> &str {
    &text[range.0.0..range.1.0]
}

fn select(doc: &mut MdDoc, start: usize, end: usize) {
    doc.apply(
        [Event::Select {
            region: Region::BetweenLocations {
                start: Location::Grapheme(Grapheme(start)),
                end: Location::Grapheme(Grapheme(end)),
            },
        }],
        &NoLayout,
    );
}

fn caret_at(doc: &mut MdDoc, offset: usize) {
    doc.apply(
        [Event::Select {
            region: Region::Location(Location::Grapheme(Grapheme(offset))),
        }],
        &NoLayout,
    );
    doc.reveal_selection = Some((Grapheme(offset), Grapheme(offset)));
    doc.bump_reveal_seq();
}

/// Every node of the parse of `text`, with where it sits.
fn nodes(text: &str) -> Vec<String> {
    let mut doc = MdDoc::new(text);
    let owned = doc.take_ast().with_root(tree);
    // The parse that borrows its arena reads the same.
    let arena = comrak::Arena::new();
    assert_eq!(tree(doc.parse(&arena)), owned, "{text:?}");
    owned
}

fn tree<'a>(root: &'a comrak::nodes::AstNode<'a>) -> Vec<String> {
    root.descendants()
        .map(|node| {
            let data = node.data.borrow();
            format!("{:?} {}", data.value, data.sourcepos)
        })
        .collect()
}

/// A `-` under a line of text is a list someone is starting. It reads as
/// any other character there would, and `--` or more still makes a
/// heading.
#[test]
fn a_single_dash_under_text_is_no_heading() {
    for text in [
        "Shopping\n-",
        "Shopping\n- ",
        "Shopping\n- \n",
        "Broken  \n-\n",
        "Two\nlines\n-\n\nafter\n",
        "Émile *et* le `café`\n   -\n",
        "> quoted\n> -\n",
        ">quoted\n>-\n",
        "- item\n  - \n",
        "> [!note] Title\n> - \n",
        "windows\r\n- \r\n\r\nafter\r\n",
    ] {
        let dash = text.rfind('-').unwrap();
        let with_a_letter = format!("{}x{}", &text[..dash], &text[dash + 1..]);
        let expected: Vec<String> = nodes(&with_a_letter)
            .iter()
            .map(|node| node.replace("Text(\"x\")", "Text(\"-\")"))
            .collect();
        assert_eq!(nodes(text), expected, "{text:?}");
    }
    for text in ["Title\n--\n", "Title\n---\n", "> Title\n> ---\n"] {
        assert!(
            constructs(text)
                .iter()
                .any(|construct| construct.kind == ConstructKind::Heading { level: 2 }),
            "{text:?}"
        );
    }
}

#[test]
fn setext_headings_draw_as_headings() {
    let text = "Title\n=====\n\nSubtitle\n---\n";

    let headings: Vec<(ConstructKind, &str, Vec<&str>)> = constructs(text)
        .iter()
        .map(|construct| {
            (
                construct.kind,
                source(text, construct.range),
                construct
                    .syntax
                    .iter()
                    .map(|range| source(text, *range))
                    .collect(),
            )
        })
        .collect();

    assert_eq!(
        headings,
        vec![
            (
                ConstructKind::Heading { level: 1 },
                "Title\n=====",
                vec!["====="]
            ),
            (
                ConstructKind::Heading { level: 2 },
                "Subtitle\n---",
                vec!["---"]
            ),
        ]
    );
}

#[test]
fn double_underscores_draw_as_strong() {
    let text = "a __bold__ word";

    let found: Vec<(ConstructKind, Vec<&str>)> = constructs(text)
        .iter()
        .map(|construct| {
            (
                construct.kind,
                construct
                    .syntax
                    .iter()
                    .map(|range| source(text, *range))
                    .collect(),
            )
        })
        .collect();

    assert_eq!(found, vec![(ConstructKind::Strong, vec!["__", "__"])]);
}

#[test]
fn pasted_non_breaking_spaces_stay_non_breaking() {
    let mut doc = MdDoc::new("ab");
    caret_at(&mut doc, 1);

    doc.apply(
        [Event::Paste {
            text: "x\u{a0}y".into(),
        }],
        &NoLayout,
    );

    assert_eq!(doc.text(), "ax\u{a0}yb");
}

#[test]
fn a_fold_marker_in_the_file_stays_as_written() {
    let text = "# Heading <!-- {\"fold\":true} -->\n\nbody\n";
    let mut doc = MdDoc::new(text);

    for offset in 0..=text.len() {
        caret_at(&mut doc, offset);
    }

    assert_eq!(doc.text(), text);
}

/// A fold marker is text like any other: a selection over it, made in
/// either direction, copies, cuts, deletes and replaces just what it
/// covers.
#[test]
fn a_selection_over_a_fold_marker_edits_only_what_it_covers() {
    let text = "# Heading <!-- {\"fold\":true} -->\n\nbody\n";
    let marker = "<!-- {\"fold\":true} -->";
    let without = "# Heading \n\nbody\n";
    for (start, end) in [(10, 32), (32, 10)] {
        let edits = [
            (Event::Copy, text),
            (Event::Cut, without),
            (
                Event::Delete {
                    region: Region::Selection,
                },
                without,
            ),
            (
                Event::Replace {
                    region: Region::Selection,
                    text: "x".into(),
                    advance_cursor: true,
                },
                "# Heading x\n\nbody\n",
            ),
        ];
        for (event, expected) in edits {
            let mut doc = MdDoc::new(text);
            select(&mut doc, start, end);
            let copies = matches!(event, Event::Copy | Event::Cut);
            doc.apply([event], &NoLayout);
            assert_eq!(doc.text(), expected, "{start}..{end}");
            if copies {
                assert_eq!(doc.copied.as_deref(), Some(marker), "{start}..{end}");
            }
        }
    }
}
