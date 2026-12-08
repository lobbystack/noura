//! Seam 2: completing a `[[` link. The text typed after `[[` is the query
//! until a `|`, `]` or a new line ends it, `#` and a heading included, and
//! picking a file or heading puts its link in place of the query and adds
//! the closing `]]` unless it already follows.

use editor_core::MdDoc;
use editor_core::input::{Event, Location, NoLayout, Region};
use editor_core::offset_types::Grapheme;

fn g(offset: usize) -> Grapheme {
    Grapheme(offset)
}

fn caret_at(doc: &mut MdDoc, offset: usize) {
    doc.apply(
        [Event::Select {
            region: Region::Location(Location::Grapheme(g(offset))),
        }],
        &NoLayout,
    );
}

fn type_text(doc: &mut MdDoc, text: &str) {
    for ch in text.chars() {
        doc.apply(
            [Event::Replace {
                region: Region::Selection,
                text: ch.to_string(),
                advance_cursor: true,
            }],
            &NoLayout,
        );
    }
}

/// What the `[[` link at the caret has typed so far.
fn query(doc: &mut MdDoc) -> Option<String> {
    doc.link_query().map(|query| query.typed)
}

fn pick(doc: &mut MdDoc, link: &str) {
    doc.apply(
        [Event::CompleteLink {
            link: link.to_owned(),
        }],
        &NoLayout,
    );
}

#[test]
fn the_query_is_what_follows_the_brackets_until_it_ends() {
    let mut doc = MdDoc::new("");
    type_text(&mut doc, "See [");
    assert_eq!(query(&mut doc), None);
    type_text(&mut doc, "[");
    assert_eq!(query(&mut doc).as_deref(), Some(""));
    type_text(&mut doc, "Old no");
    assert_eq!(query(&mut doc).as_deref(), Some("Old no"));

    for end in ["|", "]", "\n"] {
        let mut doc = MdDoc::new("");
        type_text(&mut doc, "See [[Plan");
        type_text(&mut doc, end);
        assert_eq!(query(&mut doc), None, "{end:?}");
    }

    // A heading after `#` stays in the query.
    let mut doc = MdDoc::new("");
    type_text(&mut doc, "See [[Plan#");
    assert_eq!(query(&mut doc).as_deref(), Some("Plan#"));
    type_text(&mut doc, "Go");
    assert_eq!(query(&mut doc).as_deref(), Some("Plan#Go"));
    let mut doc = MdDoc::new("");
    type_text(&mut doc, "[[#be");
    assert_eq!(query(&mut doc).as_deref(), Some("#be"));
}

#[test]
fn picking_a_heading_replaces_the_heading_after_the_hash() {
    // (text, caret, picked, text after, caret after)
    for (text, caret, link, expected, after) in [
        // Typed with nothing after it.
        ("[[Plan#go", 9, "Plan#Goals", "[[Plan#Goals]]", 14),
        // A closed link: the whole heading goes, the `]]` stays.
        (
            "[[Plan#go and]] x\n",
            9,
            "Plan#Goals",
            "[[Plan#Goals]] x\n",
            14,
        ),
        // Display text after the heading stays.
        (
            "[[Plan#go|the goals]]\n",
            9,
            "Plan#Goals",
            "[[Plan#Goals|the goals]]\n",
            12,
        ),
        // A nested heading counts as one heading.
        ("[[Plan#A#b]]\n", 9, "Plan#A B", "[[Plan#A B]]\n", 12),
        // The note's own headings.
        ("See [[#be]]\n", 9, "#Beds", "See [[#Beds]]\n", 13),
        // An embed.
        ("![[Plan#go]]\n", 10, "Plan#Goals", "![[Plan#Goals]]\n", 15),
    ] {
        let mut doc = MdDoc::new(text);
        caret_at(&mut doc, caret);
        assert!(query(&mut doc).is_some(), "{text:?}");
        pick(&mut doc, link);
        assert_eq!(doc.text(), expected, "{text:?}");
        assert_eq!(doc.selection(), (g(after), g(after)), "{text:?}");
    }
}

#[test]
fn there_is_no_query_in_code_in_plain_text_or_with_a_selection() {
    let mut doc = MdDoc::new("```\n\n```\n");
    caret_at(&mut doc, 4);
    type_text(&mut doc, "[[Plan");
    assert_eq!(query(&mut doc), None);

    let mut doc = MdDoc::new("`[[Plan` and more\n");
    caret_at(&mut doc, 7);
    assert_eq!(query(&mut doc), None);

    let mut doc = MdDoc::new("");
    doc.plaintext = true;
    type_text(&mut doc, "[[Plan");
    assert_eq!(query(&mut doc), None);

    let mut doc = MdDoc::new("[[Plan");
    doc.apply(
        [Event::Select {
            region: Region::BetweenLocations {
                start: Location::Grapheme(g(2)),
                end: Location::Grapheme(g(6)),
            },
        }],
        &NoLayout,
    );
    assert_eq!(query(&mut doc), None);
}

#[test]
fn there_is_no_query_in_math_or_a_link_destination() {
    for (text, caret) in [("$[[pl$ x\n", 5), ("[x]([[pl) y\n", 8)] {
        let mut doc = MdDoc::new(text);
        caret_at(&mut doc, caret);
        assert_eq!(query(&mut doc), None, "{text:?}");
    }

    // A wikilink beside them still takes one.
    let mut doc = MdDoc::new("$x$ [[pl and [x](y.md)\n");
    caret_at(&mut doc, 8);
    assert_eq!(query(&mut doc).as_deref(), Some("pl"));
}

#[test]
fn picking_a_file_inserts_its_link_and_closes_the_brackets() {
    let mut doc = MdDoc::new("");
    type_text(&mut doc, "See [[pl");
    pick(&mut doc, "Projects/Plan");
    assert_eq!(doc.text(), "See [[Projects/Plan]]");
    assert_eq!(doc.selection(), (g(21), g(21)));
    assert_eq!(query(&mut doc), None);

    // Text after the caret stays after the link.
    let mut doc = MdDoc::new("[[ and more\n");
    caret_at(&mut doc, 2);
    type_text(&mut doc, "pl");
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "[[Plan]] and more\n");
    assert_eq!(doc.selection(), (g(8), g(8)));
}

#[test]
fn picking_a_file_keeps_brackets_that_already_follow() {
    // The closing brackets right after the caret.
    let mut doc = MdDoc::new("See [[]] here\n");
    caret_at(&mut doc, 6);
    type_text(&mut doc, "pl");
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "See [[Plan]] here\n");
    assert_eq!(doc.selection(), (g(12), g(12)));

    // Inside a closed link, the whole target goes.
    let mut doc = MdDoc::new("[[Old no]]\n");
    caret_at(&mut doc, 5);
    assert_eq!(query(&mut doc).as_deref(), Some("Old"));
    pick(&mut doc, "Old notes");
    assert_eq!(doc.text(), "[[Old notes]]\n");
    assert_eq!(doc.selection(), (g(13), g(13)));

    // A heading or display text after the target stays.
    let mut doc = MdDoc::new("[[pl|the plan]] and [[pl#Goals]]\n");
    caret_at(&mut doc, 4);
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "[[Plan|the plan]] and [[pl#Goals]]\n");
    assert_eq!(doc.selection(), (g(6), g(6)));
    caret_at(&mut doc, 26);
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "[[Plan|the plan]] and [[Plan#Goals]]\n");
    assert_eq!(doc.selection(), (g(28), g(28)));
}

#[test]
fn picking_a_file_with_nothing_typed_keeps_brackets_that_follow() {
    let mut doc = MdDoc::new("See [[]] here\n");
    caret_at(&mut doc, 6);
    assert_eq!(query(&mut doc).as_deref(), Some(""));
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "See [[Plan]] here\n");
    assert_eq!(doc.selection(), (g(12), g(12)));
}

#[test]
fn picking_a_file_inside_an_embed_keeps_the_embed_whole() {
    // (text, caret, typed, picked, text after, caret after)
    for (text, caret, typed, link, expected, after) in [
        ("![[p]]\n", 4, "i", "pic.png", "![[pic.png]]\n", 12),
        ("![[]]\n", 3, "p", "pic.png", "![[pic.png]]\n", 12),
        ("![[]]\n", 3, "", "pic.png", "![[pic.png]]\n", 12),
        ("![[p|300]]\n", 4, "i", "pic.png", "![[pic.png|300]]\n", 10),
        (
            "See ![[N#Sec]] here\n",
            8,
            "o",
            "Note",
            "See ![[Note#Sec]] here\n",
            11,
        ),
        ("![[Plxx]]\n", 5, "", "Plan", "![[Plan]]\n", 9),
        (
            "![[Pl xx|alias]] and more\n",
            5,
            "",
            "Plan",
            "![[Plan|alias]] and more\n",
            7,
        ),
    ] {
        let mut doc = MdDoc::new(text);
        caret_at(&mut doc, caret);
        type_text(&mut doc, typed);
        assert!(query(&mut doc).is_some(), "{text:?}");
        pick(&mut doc, link);
        assert_eq!(doc.text(), expected, "{text:?}");
        assert_eq!(doc.selection(), (g(after), g(after)), "{text:?}");
    }

    // An embed being typed gets its closing brackets.
    let mut doc = MdDoc::new("");
    type_text(&mut doc, "Look ![[pi");
    pick(&mut doc, "pic.png");
    assert_eq!(doc.text(), "Look ![[pic.png]]");
}

#[test]
fn picking_a_file_keeps_later_text_on_the_line() {
    // A tag later in the sentence isn't the link's heading.
    let mut doc = MdDoc::new("See [[ about #budget\n");
    caret_at(&mut doc, 6);
    type_text(&mut doc, "pl");
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "See [[Plan]] about #budget\n");
    assert_eq!(doc.selection(), (g(12), g(12)));

    // A pipe later on the line isn't the link's display text.
    let mut doc = MdDoc::new("See [[ with a | pipe\n");
    caret_at(&mut doc, 6);
    type_text(&mut doc, "pl");
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "See [[Plan]] with a | pipe\n");

    // Nor is the next cell of a table row.
    let mut doc = MdDoc::new("| a | b |\n| - | - |\n| [[ x | y |\n");
    caret_at(&mut doc, 24);
    type_text(&mut doc, "pl");
    assert_eq!(query(&mut doc).as_deref(), Some("pl"));
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "| a | b |\n| - | - |\n| [[Plan]] x | y |\n");

    // A single bracket doesn't close the link, and stays.
    let mut doc = MdDoc::new("See [[] here\n");
    caret_at(&mut doc, 6);
    type_text(&mut doc, "pl");
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "See [[Plan]]] here\n");
    assert_eq!(doc.selection(), (g(12), g(12)));

    // A link that closes only on a later line isn't closed here.
    let mut doc = MdDoc::new("See [[\nmore]]\n");
    caret_at(&mut doc, 6);
    type_text(&mut doc, "pl");
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "See [[Plan]]\nmore]]\n");
}

#[test]
fn picking_a_file_in_a_table_keeps_the_escaped_pipe() {
    const HEAD: &str = "| a | b |\n| - | - |\n";
    // (row, carets, picked, row after, caret after): the caret sits before
    // the target, after it or between its backslash and the pipe.
    for (row, carets, link, expected, after) in [
        (
            r"| [[pl\|alias]] | x |",
            [4, 6, 7],
            "Plan",
            r"| [[Plan\|alias]] | x |",
            8,
        ),
        (
            r"| ![[pi\|300]] | x |",
            [5, 7, 8],
            "pic.png",
            r"| ![[pic.png\|300]] | x |",
            12,
        ),
    ] {
        for caret in carets {
            let mut doc = MdDoc::new(&format!("{HEAD}{row}\n"));
            caret_at(&mut doc, HEAD.len() + caret);
            // The `\` of `\|` stays out of the query.
            let typed = query(&mut doc).expect("a query");
            assert!(!typed.ends_with('\\'), "{row:?} at {caret}: {typed:?}");
            pick(&mut doc, link);
            assert_eq!(
                doc.text(),
                format!("{HEAD}{expected}\n"),
                "{row:?} at {caret}"
            );
            let after = g(HEAD.len() + after);
            assert_eq!(doc.selection(), (after, after), "{row:?} at {caret}");
        }
    }

    // Two backslashes are an escaped backslash in the target, and the
    // pipe after them is a bare one.
    let mut doc = MdDoc::new(r"[[pl\\|alias]]");
    caret_at(&mut doc, 4);
    pick(&mut doc, "Plan");
    assert_eq!(doc.text(), "[[Plan|alias]]");
}

#[test]
fn picking_an_alias_in_a_table_escapes_its_pipe() {
    const HEAD: &str = "| a | b |\n| - | - |\n";
    // (row, caret, row after, caret after)
    for (row, caret, expected, after) in [
        // Typed, with the next cell after it.
        ("| [[ga | y |", 6, r"| [[Garden\|Backyard]] | y |", 22),
        // Inside a closed link.
        ("| [[ga]] | y |", 5, r"| [[Garden\|Backyard]] | y |", 22),
    ] {
        let mut doc = MdDoc::new(&format!("{HEAD}{row}\n"));
        caret_at(&mut doc, HEAD.len() + caret);
        assert!(query(&mut doc).is_some(), "{row:?}");
        pick(&mut doc, "Garden|Backyard");
        assert_eq!(doc.text(), format!("{HEAD}{expected}\n"), "{row:?}");
        let after = g(HEAD.len() + after);
        assert_eq!(doc.selection(), (after, after), "{row:?}");
    }

    // Outside a table the pipe stays bare.
    let mut doc = MdDoc::new("");
    type_text(&mut doc, "See [[ga");
    pick(&mut doc, "Garden|Backyard");
    assert_eq!(doc.text(), "See [[Garden|Backyard]]");
}

#[test]
fn picking_an_alias_replaces_the_link_s_label_and_keeps_its_heading() {
    const HEAD: &str = "| a | b |\n| - | - |\n";
    // (text, caret, text after, caret after)
    for (text, caret, expected, after) in [
        ("[[ga|old]] x\n", 4, "[[Garden|Backyard]] x\n", 17),
        ("[[ga#Beds|old]]\n", 4, "[[Garden#Beds|Backyard]]\n", 22),
        ("[[ga#Beds]]\n", 4, "[[Garden#Beds|Backyard]]\n", 22),
        ("![[ga|300]]\n", 5, "![[Garden|Backyard]]\n", 18),
        // In a table cell, with the cell's `\|`.
        (
            &format!("{HEAD}| [[ga\\|old]] | y |\n"),
            HEAD.len() + 6,
            &format!("{HEAD}| [[Garden\\|Backyard]] | y |\n"),
            HEAD.len() + 20,
        ),
        (
            &format!("{HEAD}| [[ga#Beds\\|old]] | y |\n"),
            HEAD.len() + 6,
            &format!("{HEAD}| [[Garden#Beds\\|Backyard]] | y |\n"),
            HEAD.len() + 25,
        ),
    ] {
        let mut doc = MdDoc::new(text);
        caret_at(&mut doc, caret);
        assert!(query(&mut doc).is_some(), "{text:?}");
        pick(&mut doc, "Garden|Backyard");
        assert_eq!(doc.text(), expected, "{text:?}");
        assert_eq!(doc.selection(), (g(after), g(after)), "{text:?}");
    }
}

#[test]
fn picking_a_file_keeps_markup_after_the_target() {
    // (text, caret, text after): a backtick or `*` may open code or
    // emphasis that the `]]` belongs to, so the pick replaces only what's
    // typed, as a single bracket makes it do.
    for (text, caret, expected) in [
        (
            "text [[pl **bold]]** more\n",
            9,
            "text [[Plan]] **bold]]** more\n",
        ),
        ("See [[pl `x]]` end\n", 8, "See [[Plan]] `x]]` end\n"),
        ("[[pl*x|y]]\n", 4, "[[Plan]]*x|y]]\n"),
        ("[[a[b]] c\n", 3, "[[Plan]][b]] c\n"),
    ] {
        let mut doc = MdDoc::new(text);
        caret_at(&mut doc, caret);
        assert!(query(&mut doc).is_some(), "{text:?}");
        pick(&mut doc, "Plan");
        assert_eq!(doc.text(), expected, "{text:?}");
    }
}

#[test]
fn undo_takes_back_the_picked_link() {
    let mut doc = MdDoc::new("");
    type_text(&mut doc, "[[pl");
    pick(&mut doc, "Plan");
    doc.apply([Event::Undo], &NoLayout);
    assert_eq!(doc.text(), "[[pl");
}
