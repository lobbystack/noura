//! Seam 2: frontmatter shown in the text and `$$` math count only when
//! their closing line falls within a 256 KiB lookahead, and otherwise parse
//! as ordinary Markdown. Frontmatter keys get no heading, tag or link
//! styling.

use editor_core::MdDoc;
use editor_core::constructs::{Construct, ConstructKind};
use editor_core::offset_types::Grapheme;

const LOOKAHEAD: usize = 256 * 1024;

fn constructs(text: &str) -> Vec<Construct> {
    let mut doc = MdDoc::new(text);
    let constructs = doc.constructs();
    assert_eq!(doc.text(), text);
    constructs
}

fn kinds(text: &str) -> Vec<ConstructKind> {
    constructs(text)
        .into_iter()
        .map(|construct| construct.kind)
        .collect()
}

/// The source text of `range` in an ASCII note.
fn source(text: &str, range: (Grapheme, Grapheme)) -> &str {
    &text[range.0.0..range.1.0]
}

/// Lines of 1 KiB, `kib` of them, each starting with `start`.
fn filler(start: &str, kib: usize) -> String {
    let line = format!("{start}{}\n", "x".repeat(1023 - start.len()));
    line.repeat(kib)
}

#[test]
fn frontmatter_keys_get_no_heading_tag_or_link_styling() {
    let text =
        "---\ntitle: Plan\ntags: [a, \"#b\"]\nlink: \"[[Note]]\"\nmore: text\n---\n\nBody #tag\n";

    let found: Vec<(ConstructKind, &str, Vec<&str>)> = constructs(text)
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
        found,
        vec![
            (
                ConstructKind::Frontmatter,
                "---\ntitle: Plan\ntags: [a, \"#b\"]\nlink: \"[[Note]]\"\nmore: text\n---",
                vec!["---", "---"]
            ),
            (ConstructKind::Tag, "#tag", vec![]),
        ]
    );
}

#[test]
fn frontmatter_closes_with_dashes_or_dots_and_spaces_after_them() {
    for text in [
        "---  \ntitle: x\n---\nBody\n",
        "---\ntitle: x\n...\nBody\n",
        "---\ntitle: x\n---\t\nBody\n",
        "---\r\ntitle: x\r\n---\r\nBody\n",
    ] {
        assert_eq!(kinds(text)[0], ConstructKind::Frontmatter, "{text:?}");
    }
}

#[test]
fn an_unclosed_opening_rule_is_ordinary_markdown() {
    assert_eq!(
        kinds("---\n# Heading\n"),
        vec![ConstructKind::Heading { level: 1 }]
    );
    assert!(!kinds("---\ntext\n").contains(&ConstructKind::Frontmatter));
}

#[test]
fn frontmatter_closed_past_the_lookahead_is_ordinary_markdown() {
    let near = format!("---\n{}---\n# After\n", filler("key: ", 200));
    let far = format!("---\n{}---\n# After\n", filler("key: ", 300));
    assert!(near.len() < LOOKAHEAD && far.len() > LOOKAHEAD);

    assert_eq!(
        kinds(&near),
        vec![
            ConstructKind::Frontmatter,
            ConstructKind::Heading { level: 1 }
        ]
    );
    let far_kinds = kinds(&far);
    assert!(!far_kinds.contains(&ConstructKind::Frontmatter));
    assert!(far_kinds.contains(&ConstructKind::Heading { level: 1 }));
}

#[test]
fn display_math_closed_past_the_lookahead_is_ordinary_markdown() {
    let near = format!("$$\n*a*\n{}$$\n", filler("b ", 200));
    let far = format!("$$\n*a*\n{}$$\n", filler("b ", 300));

    assert_eq!(kinds(&near), vec![ConstructKind::Math { display: true }]);
    let far_kinds = kinds(&far);
    assert!(!far_kinds.contains(&ConstructKind::Math { display: true }));
    assert!(far_kinds.contains(&ConstructKind::Emphasis));
}

/// A lone carriage return inside frontmatter used to make the editor read
/// every line after it one line off, and a callout there drew its type
/// from the line above.
#[test]
fn a_lone_carriage_return_in_frontmatter_shifts_nothing_after_it() {
    let text = "---\na\rb\n---\n> [!note] A\n> body\n";

    let found: Vec<(ConstructKind, &str, Option<String>)> = constructs(text)
        .into_iter()
        .map(|construct| {
            (
                construct.kind,
                source(text, construct.range),
                construct.label,
            )
        })
        .collect();

    assert_eq!(
        found,
        vec![
            (ConstructKind::Frontmatter, "---\na\rb\n---", None),
            (
                ConstructKind::Callout,
                "> [!note] A\n> body",
                Some("Note".to_string())
            ),
        ]
    );
}

#[test]
fn frontmatter_disabled_treats_leading_dividers_as_thematic_breaks() {
    use editor_core::comrak::{Arena, nodes::NodeValue};

    let prose = "---\n\nFirst passage\n\n---\n\nSecond passage\n";
    let mut doc = MdDoc::new(prose);
    doc.frontmatter = false;
    assert_eq!(doc.frontmatter_range(), None);
    let found = doc.constructs();
    assert!(
        !found
            .iter()
            .any(|construct| construct.kind == ConstructKind::Frontmatter),
        "{found:?}"
    );
    assert!(
        !found
            .iter()
            .any(|construct| construct.kind == ConstructKind::CodeBlock),
        "{found:?}"
    );
    assert_eq!(doc.bounds.frontmatter, None);
    assert_eq!(doc.text(), prose);

    let arena = Arena::new();
    let root = doc.parse(&arena);
    let breaks = root
        .descendants()
        .filter(|node| matches!(node.data.borrow().value, NodeValue::ThematicBreak))
        .count();
    let code_blocks = root
        .descendants()
        .filter(|node| matches!(node.data.borrow().value, NodeValue::CodeBlock(_)))
        .count();
    assert_eq!(breaks, 2);
    assert_eq!(code_blocks, 0);

    // Even a block shaped like YAML stays ordinary Markdown when frontmatter
    // parsing is disabled (as for a managed note's body).
    let yaml_like = "---\ntitle: Plan\n---\n\nBody\n";
    let mut doc = MdDoc::new(yaml_like);
    doc.frontmatter = false;
    assert_eq!(doc.frontmatter_range(), None);
    let found = doc.constructs();
    assert!(
        !found
            .iter()
            .any(|construct| construct.kind == ConstructKind::Frontmatter),
        "{found:?}"
    );
    assert!(
        !found
            .iter()
            .any(|construct| construct.kind == ConstructKind::CodeBlock),
        "{found:?}"
    );
    assert_eq!(doc.bounds.frontmatter, None);
    assert_eq!(doc.text(), yaml_like);

    let arena = Arena::new();
    let root = doc.parse(&arena);
    assert!(
        !root
            .descendants()
            .any(|node| matches!(node.data.borrow().value, NodeValue::CodeBlock(_)))
    );
    assert!(
        root.descendants()
            .any(|node| matches!(node.data.borrow().value, NodeValue::ThematicBreak))
    );
}

#[test]
fn in_place_parse_with_frontmatter_disabled_matches_full_parse() {
    use editor_core::input::{Event, Location, NoLayout, Region};
    use std::time::Duration;

    let body = "Paragraph line.\n\n".repeat(40);
    let text = format!("---\ntitle: Plan\n---\n\n{body}");
    let mut doc = MdDoc::new(&text);
    doc.frontmatter = false;
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    let at = text.find("Paragraph").unwrap();
    doc.apply(
        [
            Event::Select {
                region: Region::Location(Location::Grapheme(Grapheme(at))),
            },
            Event::Replace {
                region: Region::Selection,
                text: "Edited ".to_owned(),
                advance_cursor: true,
            },
        ],
        &NoLayout,
    );
    assert_eq!(doc.frontmatter_range(), None);
    assert_eq!(doc.bounds.frontmatter, None);

    let mut fresh = MdDoc::new(doc.text());
    fresh.frontmatter = false;
    assert_eq!(doc.constructs(), fresh.constructs());
    assert_eq!(fresh.bounds.frontmatter, None);

    // The background full parse also preserves `frontmatter = false`.
    doc.hold_background_parses(false);
    assert!(doc.wait_for_background_parse(Duration::from_secs(5)));
    let ast = doc.take_ast();
    doc.put_ast(ast);
    assert_eq!(doc.bounds.frontmatter, None);
    assert_eq!(doc.constructs(), fresh.constructs());
}

/// Typing a second property inside an unmanaged file's frontmatter one
/// character at a time keeps the block recognized as frontmatter at every
/// keystroke and never flashes it into a Setext heading before `:` is typed.
#[test]
fn typing_a_frontmatter_property_letter_by_letter_stays_frontmatter() {
    use editor_core::comrak::{Arena, nodes::NodeValue};
    use editor_core::input::{Event, Location, NoLayout, Region};

    let initial = "---\ntitle: Plan\n---\n\nBody\n";
    let mut doc = MdDoc::new(initial);
    let insert_at = initial.find("\n---").unwrap();
    doc.apply(
        [Event::Select {
            region: Region::Location(Location::Grapheme(Grapheme(insert_at))),
        }],
        &NoLayout,
    );

    let mut typed = String::new();
    for ch in "\nstatus: open".chars() {
        typed.push(ch);
        doc.apply(
            [Event::Replace {
                region: Region::Selection,
                text: ch.to_string(),
                advance_cursor: true,
            }],
            &NoLayout,
        );

        let current = doc.text().to_owned();
        let close_end = current.find("\n---").unwrap() + 4;
        let expected_range = (Grapheme(0), Grapheme(close_end));
        assert_eq!(
            doc.frontmatter_range(),
            Some(expected_range),
            "frontmatter lost after typing {typed:?}: {current:?}"
        );

        let found = doc.constructs();
        assert_eq!(
            found.first().map(|c| (c.kind, c.range)),
            Some((ConstructKind::Frontmatter, expected_range)),
            "frontmatter construct changed after typing {typed:?}: {found:?}"
        );
        assert!(
            !found
                .iter()
                .any(|c| matches!(c.kind, ConstructKind::Heading { .. })),
            "flashed into a heading after typing {typed:?}: {found:?}"
        );

        let arena = Arena::new();
        let root = doc.parse(&arena);
        assert!(
            !root
                .descendants()
                .any(|node| matches!(node.data.borrow().value, NodeValue::Heading(_))),
            "AST parsed a heading after typing {typed:?}: {current:?}"
        );
    }

    assert_eq!(doc.text(), "---\ntitle: Plan\nstatus: open\n---\n\nBody\n");
}
