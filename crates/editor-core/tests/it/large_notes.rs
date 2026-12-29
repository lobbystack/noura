//! Seam 2: typing in a large note reparses only what the edit reaches, so
//! it never waits for a full parse; full parses run in the background, and
//! one of text that has changed since is dropped.

use std::sync::mpsc;
use std::time::Duration;

use editor_core::comrak::nodes::{AstNode, NodeValue};
use editor_core::input::{Event, Location, NoLayout, Region};
use editor_core::offset_types::Grapheme;
use editor_core::{Ast, MdDoc};
use proptest::prelude::*;

/// Trial S1's 1 MB note.
fn large_note() -> String {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../editor-egui/tests/fixtures/large-note.md"
    );
    std::fs::read_to_string(path).expect("the 1 MB fixture is checked in")
}

fn caret_at(doc: &mut MdDoc, offset: usize) {
    doc.apply(
        [Event::Select {
            region: Region::Location(Location::Grapheme(Grapheme(offset))),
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

/// The grapheme offset of the end of the first `anchor` in `doc`.
fn after(doc: &MdDoc, anchor: &str) -> usize {
    let byte = doc.text().find(anchor).expect("the note holds it") + anchor.len();
    doc.buffer
        .current
        .segs
        .offset_to_char(editor_core::offset_types::Byte(byte))
        .0
}

/// Whether the parse of `doc`'s text holds text containing `needle`.
fn parse_holds(doc: &mut MdDoc, needle: &str) -> bool {
    doc.with_ast(|_, root| {
        root.descendants().any(|node: &AstNode<'_>| {
            matches!(&node.data.borrow().value, NodeValue::Text(text) if text.contains(needle))
        })
    })
}

/// Every node of a tree, one line each.
fn dump(ast: &Ast) -> Vec<String> {
    let mut out = Vec::new();
    ast.with_root(|root| {
        for node in root.descendants() {
            let data = node.data.borrow();
            out.push(format!("{:?} {}", data.value, data.sourcepos));
        }
    });
    out
}

/// Asserts that `doc`'s parse and bounds are what a fresh document on its
/// text builds.
fn assert_matches_fresh_parse(doc: &mut MdDoc) {
    assert!(parses_as_fresh(doc), "the parse");
    assert_bounds_match_fresh_parse(doc);
}

/// Whether `doc`'s parse is the one a fresh document on its text makes.
fn parses_as_fresh(doc: &mut MdDoc) -> bool {
    let expected = MdDoc::new(doc.text()).take_ast();
    let got = doc.take_ast();
    let same = dump(&got) == dump(&expected);
    doc.put_ast(got);
    same
}

/// Asserts that `doc`'s bounds are the ones a fresh document on its text
/// builds.
fn assert_bounds_match_fresh_parse(doc: &mut MdDoc) {
    let mut fresh = MdDoc::new(doc.text());
    let ast = fresh.take_ast();
    fresh.put_ast(ast);
    assert_eq!(doc.bounds.source_lines, fresh.bounds.source_lines, "lines");
    assert_eq!(doc.bounds.words, fresh.bounds.words, "words");
    assert_eq!(
        doc.bounds.inline_paragraphs, fresh.bounds.inline_paragraphs,
        "inline paragraphs"
    );
    assert_eq!(doc.bounds.images, fresh.bounds.images, "images");
    assert_eq!(doc.bounds.spans, fresh.bounds.spans, "spans");
    assert_eq!(
        doc.bounds.frontmatter, fresh.bounds.frontmatter,
        "frontmatter"
    );
}

#[test]
fn typing_in_the_1_mb_note_never_waits_for_a_full_parse() {
    let mut doc = MdDoc::new(&large_note());
    doc.hold_background_parses(true);
    caret_at(&mut doc, 0);
    let opened = doc.parse_stats();
    assert_eq!(opened.full_parses, 1, "opening parses the note once");
    let middle = after(
        &doc,
        "Halfway through the year, the team reviewed every open plan.",
    );

    // Type with full parses held back: if typing waited for one, it would
    // never finish.
    let (done, finished) = mpsc::channel();
    let typing = std::thread::spawn(move || {
        caret_at(&mut doc, middle);
        type_text(&mut doc, " Zebras cross here.");
        doc.apply([Event::Newline { shift: false }], &NoLayout);
        type_text(&mut doc, "Quokkas");
        done.send(()).unwrap();
        doc
    });
    finished
        .recv_timeout(Duration::from_secs(300))
        .expect("typing finished while full parses were held back");
    let mut doc = typing.join().unwrap();

    let stats = doc.parse_stats();
    assert_eq!(stats.full_parses, opened.full_parses, "no full parse ran");
    assert_eq!(stats.installed, 0);
    assert!(stats.in_place >= 27, "{stats:?}");
    assert!(
        doc.text()
            .contains("open plan. Zebras cross here.\nQuokkas")
    );
    assert!(parse_holds(&mut doc, "Zebras cross here."));
    assert!(parse_holds(&mut doc, "Quokkas"));

    // The full parse catches up once it may.
    doc.hold_background_parses(false);
    assert!(doc.wait_for_background_parse(Duration::from_secs(300)));
    let ast = doc.take_ast();
    doc.put_ast(ast);
    assert_eq!(doc.parse_stats().installed, 1);
    assert_eq!(doc.parse_stats().full_parses, opened.full_parses);
}

/// Starting a list under a line of text, one key at a time, in a note
/// large enough to reparse in place.
#[test]
fn a_list_started_under_a_line_reparses_in_place_as_a_full_parse_reads_it() {
    let note: String = (0..40)
        .map(|n| format!("## Day {n}\n\nNotes for day {n}.\n\n"))
        .collect();
    let mut doc = MdDoc::new(&note);
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    let day = after(&doc, "Notes for day 20.");
    caret_at(&mut doc, day);
    for typed in ["\n", "-", " ", "m", "i", "l", "k"] {
        type_text(&mut doc, typed);
        assert_matches_fresh_parse(&mut doc);
    }
}

#[test]
fn a_background_parse_of_text_that_changed_since_is_dropped() {
    let note: String = (0..400)
        .map(|n| format!("## Day {n}\n\nNotes for day {n}, with a [link](https://example.com/{n}).\n\n- one\n- two\n\n"))
        .collect();
    let mut doc = MdDoc::new(&note);
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    let day = after(&doc, "Notes for day 200");
    caret_at(&mut doc, day);
    type_text(&mut doc, "!");

    // The parse of that text finishes, then the file changes outside the
    // editor before the editor takes the parse in.
    doc.hold_background_parses(false);
    assert!(doc.wait_for_background_parse(Duration::from_secs(60)));
    let outside = doc
        .text()
        .replace("Notes for day 3,", "Notes for day three,");
    doc.buffer.reload(outside.clone());
    doc.buffer.update();
    doc.bump_text_seq();

    let ast = doc.take_ast();
    doc.put_ast(ast);
    let stats = doc.parse_stats();
    assert_eq!(stats.dropped, 1, "{stats:?}");
    assert_eq!(stats.installed, 0, "{stats:?}");
    assert!(parse_holds(&mut doc, "day three"));

    assert!(doc.wait_for_background_parse(Duration::from_secs(60)));
    assert_matches_fresh_parse(&mut doc);
    assert_eq!(doc.parse_stats().installed, 1);
}

#[test]
fn the_background_parse_corrects_an_edit_that_reaches_past_its_blocks() {
    let note: String = (0..4000)
        .map(|n| format!("Paragraph {n} of the note.\n\n"))
        .collect();
    let mut doc = MdDoc::new(&note);
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    let at = after(&doc, "of the note.\n\nParagraph 99 of the note.\n\n");
    caret_at(&mut doc, at);

    // An opening fence turns every paragraph after it into code.
    type_text(&mut doc, "```\n");
    assert!(
        !parses_as_fresh(&mut doc),
        "the in-place reparse stops at the blocks around the fence"
    );

    doc.hold_background_parses(false);
    assert!(doc.wait_for_background_parse(Duration::from_secs(60)));
    assert_matches_fresh_parse(&mut doc);
    assert!(doc.parse_stats().installed >= 1);
}

/// A large note of Obsidian-style syntax: frontmatter, callouts, tags,
/// comments, embeds and `$$` blocks whose lines look like block syntax.
fn obsidian_note(sections: usize) -> String {
    let mut note = String::from("---\ntags: [garden]\naliases: [Plot]\n---\n\n");
    for n in 0..sections {
        note.push_str(&format!(
            "## Bed {n}\n\n> [!tip]- Water {n}\n> Twice a week #garden/bed{n}\n\n\
             Planted %%seed {n}%% ==tomatoes== by <u>hand</u> ^bed-{n}\n\n\
             ![[Plan {n}]]\n\n$$\n- x_{n}\n# y\n> z\n$$\n\n"
        ));
    }
    note
}

#[test]
fn edits_in_place_keep_spans_frontmatter_and_display_math_as_a_full_parse_reads_them() {
    let mut doc = MdDoc::new(&obsidian_note(60));
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    caret_at(&mut doc, 0);
    let opened = doc.parse_stats();

    // Type in a tag, a comment, a callout's title and a `$$` block.
    for (anchor, typed) in [
        ("#garden/bed30", "x"),
        ("%%seed 31", " more"),
        ("Water 32", " daily"),
        ("$$\n- x_33", " + 1"),
        ("![[Plan 34", " B"),
    ] {
        let at = after(&doc, anchor);
        caret_at(&mut doc, at);
        type_text(&mut doc, typed);
        assert_matches_fresh_parse(&mut doc);
    }
    // Return inside display math: the new line stays math.
    let at = after(&doc, "$$\n- x_35");
    caret_at(&mut doc, at);
    doc.apply([Event::Newline { shift: false }], &NoLayout);
    type_text(&mut doc, "- w");
    assert_matches_fresh_parse(&mut doc);

    // Frontmatter edits keep the frontmatter.
    let at = after(&doc, "aliases: [Plot");
    caret_at(&mut doc, at);
    type_text(&mut doc, ", Bed");
    assert_matches_fresh_parse(&mut doc);
    assert!(doc.bounds.frontmatter.is_some());

    let stats = doc.parse_stats();
    assert_eq!(stats.full_parses, opened.full_parses, "{stats:?}");
    assert!(stats.in_place > 20, "{stats:?}");
}

#[test]
fn an_edit_beside_display_math_past_the_lookahead_parses_the_whole_note() {
    // One paragraph whose `$$` signs sit more than 256 KiB apart: the
    // signs read as text, which only a full parse finds.
    let filler = "word ".repeat(60 * 1024);
    let note = format!("Intro.\n\n$$ {filler} $$ end.\n\nAfter.\n");
    let mut doc = MdDoc::new(&note);
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    caret_at(&mut doc, 0);
    let opened = doc.parse_stats();
    let at = after(&doc, "$$ word");
    caret_at(&mut doc, at);
    type_text(&mut doc, "s");

    assert_matches_fresh_parse(&mut doc);
    let math = doc.with_ast(|_, root| {
        root.descendants()
            .any(|node| matches!(node.data.borrow().value, NodeValue::Math(_)))
    });
    assert!(!math, "the distant signs read as text");
    assert!(doc.parse_stats().full_parses > opened.full_parses);
}

#[test]
fn edits_away_from_display_math_past_the_lookahead_reparse_in_place() {
    let filler = "word ".repeat(60 * 1024);
    let rest: String = (0..200).map(|n| format!("Paragraph {n}.\n\n")).collect();
    let note = format!("# Title\n\n$$ {filler} $$ end.\n\n{rest}");
    let mut doc = MdDoc::new(&note);
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    caret_at(&mut doc, 0);
    let opened = doc.parse_stats();

    // In the heading before the math, in the paragraph after it, and far
    // past it.
    for (anchor, typed) in [
        ("# Ti", "abc"),
        ("Paragraph 0", "y"),
        ("Paragraph 150", "z"),
    ] {
        let at = after(&doc, anchor);
        caret_at(&mut doc, at);
        type_text(&mut doc, typed);
        assert_matches_fresh_parse(&mut doc);
    }
    let stats = doc.parse_stats();
    assert_eq!(stats.full_parses, opened.full_parses, "{stats:?}");
    assert_eq!(stats.in_place, 5, "{stats:?}");
}

#[test]
fn joining_a_paragraph_onto_display_math_past_the_lookahead_reads_it_again() {
    let filler = "word ".repeat(60 * 1024);
    let rest: String = (0..50).map(|n| format!("Paragraph {n}.\n\n")).collect();
    let backspace = Event::Delete {
        region: Region::SelectionOrAdvance {
            advance: editor_core::input::Advance::By(editor_core::input::Increment::Char),
            backwards: true,
        },
    };
    let typing = Event::Replace {
        region: Region::Selection,
        text: "y".into(),
        advance_cursor: true,
    };
    // Once the paragraphs join, the intro's `$$` pairs with the one that
    // opened the distant math, or its backtick opens a code span that
    // takes the math in. Backspace at the math's line joins them, and so
    // does typing on the empty line above it.
    for (intro, anchor, event, joined, reads_as) in [
        (
            "$$ x",
            "Intro $$ x\n\n",
            &backspace,
            "Intro $$ x\n$$ word",
            "math",
        ),
        (
            "$$ x",
            "Intro $$ x\n",
            &typing,
            "Intro $$ x\ny\n$$ word",
            "math",
        ),
        (
            "`x",
            "Intro `x\n\n",
            &backspace,
            "Intro `x\n$$ word",
            "code",
        ),
        ("`x", "Intro `x\n", &typing, "Intro `x\ny\n$$ word", "code"),
    ] {
        let note = format!("{rest}Intro {intro}\n\n$$ {filler} $$ end` here.\n\n{rest}");
        let mut doc = MdDoc::new(&note);
        doc.set_large_note_bytes(0);
        doc.hold_background_parses(true);
        let reads = |doc: &mut MdDoc| {
            doc.with_ast(|_, root| {
                root.descendants()
                    .any(|node| match &node.data.borrow().value {
                        NodeValue::Math(_) => reads_as == "math",
                        NodeValue::Code(_) => reads_as == "code",
                        _ => false,
                    })
            })
        };
        assert!(!reads(&mut doc), "{intro}");

        let at = after(&doc, anchor);
        caret_at(&mut doc, at);
        doc.apply([event.clone()], &NoLayout);

        assert!(doc.text().contains(joined), "{intro}");
        assert_matches_fresh_parse(&mut doc);
        assert!(reads(&mut doc), "the joined paragraph reads as {reads_as}");
    }
}

#[test]
fn a_table_that_takes_the_closing_line_of_display_math_past_the_lookahead_reads_it_again() {
    // A delimiter row under the paragraph's last line makes that line a
    // table's header, so the math loses its closing signs.
    let filler = "word ".repeat(60 * 1024);
    let rest: String = (0..50).map(|n| format!("Paragraph {n}.\n\n")).collect();
    let note = format!("{rest}$$ {filler}\nx $$ | y\n\n{rest}");
    let mut doc = MdDoc::new(&note);
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    let at = after(&doc, "x $$ | y");
    caret_at(&mut doc, at);
    doc.apply([Event::Newline { shift: false }], &NoLayout);
    type_text(&mut doc, "|---|---|");

    assert!(doc.text().contains("x $$ | y\n|---|---|\n"));
    assert_matches_fresh_parse(&mut doc);
    let table = doc.with_ast(|_, root| {
        root.children()
            .any(|node| matches!(node.data.borrow().value, NodeValue::Table(_)))
    });
    assert!(table);
}

#[test]
fn a_lockbook_fold_marker_in_the_text_keeps_edits_in_place() {
    // Nothing folds, so a marker a file already holds is text like any
    // other and doesn't make each edit parse the whole note.
    let mut note = String::from("# Plans <!-- {\"fold\":true} -->\n\n");
    for n in 0..300 {
        note.push_str(&format!("Paragraph {n}.\n\n"));
    }
    let mut doc = MdDoc::new(&note);
    doc.set_large_note_bytes(0);
    doc.hold_background_parses(true);
    caret_at(&mut doc, 0);
    let opened = doc.parse_stats();

    for (anchor, typed) in [("# Pl", "x"), ("Paragraph 150", "y")] {
        let at = after(&doc, anchor);
        caret_at(&mut doc, at);
        type_text(&mut doc, typed);
        assert_matches_fresh_parse(&mut doc);
    }
    let stats = doc.parse_stats();
    assert_eq!(stats.full_parses, opened.full_parses, "{stats:?}");
    assert_eq!(stats.in_place, 2, "{stats:?}");
}

/// A note of blocks that commonly sit side by side.
fn note() -> impl Strategy<Value = String> {
    let block = prop_oneof![
        "[a-z ]{1,30}",
        "#{1,3} [a-z]{1,10}",
        "- [a-z]{1,8}\n  - [a-z]{1,8}\n- [a-z]{1,8}",
        "> [a-z ]{1,12}\n[a-z ]{1,12}",
        "1\\. [a-z]{1,8}\n2\\. [a-z]{1,8}",
        "\\*\\*[a-z]{1,6}\\*\\* !\\[i\\]\\(x\\) [a-z]{1,6}",
        "\\| a \\| b \\|\n\\|---\\|---\\|\n\\| [a-z]{1,4} \\| c \\|",
        "- \\[ \\] [a-z]{1,8}\n- \\[x\\] [a-z]{1,8}",
        "> \\[!note\\] [a-z]{1,8}\n> [a-z]{1,8}",
        "```\n[a-z]{1,8}\n```",
        "<!-- [a-z]{1,8} -->",
        "    [a-z]{1,8}",
        "---",
        "[a-z]{1,4} #[a-z]{1,5} %%[a-z]{1,4}%% ==[a-z]{1,4}== \\^[a-z]{1,4}",
        "[a-z]{1,4} <u>[a-z]{1,4}</u> !\\[\\[[a-z]{1,6}\\|[0-9]{1,3}\\]\\]",
        "!\\[\\[[a-z]{1,6}\\]\\]",
        "\\$\\$\n- [a-z]{1,4}\n# [a-z]{1,4}\n\\$\\$",
        "\\$[a-z]{1,4}\\$ and \\$5 or \\$10",
    ];
    prop::collection::vec((block, 0..3usize), 1..10).prop_map(|blocks| {
        blocks
            .into_iter()
            .map(|(block, blank)| format!("{block}\n{}", "\n".repeat(blank)))
            .collect()
    })
}

/// An edit the editor makes: typing, Return or Backspace somewhere.
fn edit() -> impl Strategy<Value = (prop::sample::Index, Event)> {
    let event = prop_oneof![
        "[a-z ]{1,3}".prop_map(|text| Event::Replace {
            region: Region::Selection,
            text,
            advance_cursor: true,
        }),
        Just(Event::Newline { shift: false }),
        Just(Event::Delete {
            region: Region::SelectionOrAdvance {
                advance: editor_core::input::Advance::By(editor_core::input::Increment::Char),
                backwards: true,
            },
        }),
    ];
    (any::<prop::sample::Index>(), event)
}

proptest! {
    #![proptest_config(ProptestConfig {
        max_global_rejects: 100_000,
        ..ProptestConfig::default()
    })]
    #[test]
    fn edits_reparsed_in_place_leave_the_parse_and_bounds_a_full_parse_builds(
        note in note(),
        edits in prop::collection::vec(edit(), 1..6),
    ) {
        let mut doc = MdDoc::new(&note);
        doc.set_large_note_bytes(0);
        doc.hold_background_parses(true);
        for (at, event) in edits {
            let at = at.index(doc.last_cursor_position().0 + 1);
            caret_at(&mut doc, at);
            doc.apply([event], &NoLayout);
        }
        // An edit that reaches past the reparsed blocks, as one that opens
        // a code fence does, leaves a different parse until the background
        // parse arrives.
        prop_assume!(parses_as_fresh(&mut doc));
        assert_bounds_match_fresh_parse(&mut doc);
    }
}
