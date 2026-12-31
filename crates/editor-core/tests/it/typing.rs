//! Seam 2: typing into a note through `editor-core` alone, with no layout
//! and no UI.

use editor_core::MdDoc;
use editor_core::comrak::nodes::NodeValue;
use editor_core::input::{Advance, Event, Increment, Location, NoLayout, Region};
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

fn backspace() -> Event {
    Event::Delete {
        region: Region::SelectionOrAdvance {
            advance: Advance::By(Increment::Char),
            backwards: true,
        },
    }
}

#[test]
fn typing_inserts_at_the_caret_and_moves_it() {
    let mut doc = MdDoc::new("# Title\n");
    caret_at(&mut doc, 7);

    type_text(&mut doc, " here");

    assert_eq!(doc.text(), "# Title here\n");
    assert_eq!(doc.selection(), (g(12), g(12)));
}

#[test]
fn return_in_a_list_item_starts_the_next_item() {
    let mut doc = MdDoc::new("- one");
    caret_at(&mut doc, 5);

    doc.apply([Event::Newline { shift: false }], &NoLayout);
    type_text(&mut doc, "two");

    assert_eq!(doc.text(), "- one\n- two");
    assert_eq!(doc.selection(), (g(11), g(11)));
}

/// Return after a link's address goes on behind the link. A line break in
/// the address would end the link and leave its `)` on the next line.
#[test]
fn return_in_a_links_address_goes_on_after_the_link() {
    for (text, caret, after) in [
        ("Read the [guide](https://a.example) now", 34, 35),
        ("Read the [guide](https://a.example) now", 20, 35),
        ("- [guide](a.md)", 14, 15),
        ("![plan](a.png)", 13, 14),
    ] {
        let mut doc = MdDoc::new(text);
        caret_at(&mut doc, caret);

        doc.apply([Event::Newline { shift: false }], &NoLayout);

        assert_eq!(doc.text(), text);
        assert_eq!(doc.selection(), (g(after), g(after)), "{text}");
    }
    // In the label, and in a web address of its own, Return breaks the line.
    for (text, caret, broken) in [
        ("[guide](a.md)", 3, "[gu\nide](a.md)"),
        ("https://a.example", 17, "https://a.example\n"),
    ] {
        let mut doc = MdDoc::new(text);
        caret_at(&mut doc, caret);

        doc.apply([Event::Newline { shift: false }], &NoLayout);

        assert_eq!(doc.text(), broken);
    }
}

/// Pressing Cmd+K then Return without entering an address (or with only
/// spaces) unwraps the empty link instead of leaving `[text]()` or `[]()`.
#[test]
fn return_without_a_link_address_unwraps_the_empty_link() {
    // With selected text: Cmd+K wraps the selection, and Return without a URL
    // restores the plain text with no empty Markdown link left behind.
    let mut doc = MdDoc::new("Read the guide now");
    doc.apply(
        [Event::Select {
            region: Region::BetweenLocations {
                start: Location::Grapheme(g(9)),
                end: Location::Grapheme(g(14)),
            },
        }],
        &NoLayout,
    );
    doc.apply(
        [Event::Format(editor_core::commands::Format::Link)],
        &NoLayout,
    );
    assert_eq!(doc.text(), "Read the [guide]() now");
    doc.apply([Event::Newline { shift: false }], &NoLayout);
    assert_eq!(doc.text(), "Read the guide now");
    assert_eq!(doc.selection(), (g(14), g(14)));

    // Whitespace-only address also unwraps on Return.
    let mut doc = MdDoc::new("Read the [guide](   ) now");
    caret_at(&mut doc, 19);
    doc.apply([Event::Newline { shift: false }], &NoLayout);
    assert_eq!(doc.text(), "Read the guide now");
    assert_eq!(doc.selection(), (g(14), g(14)));

    // Without selected text: Format::Link inserts `[]()` with caret inside `[]`,
    // and Return removes it instead of leaving `[]()` or splitting it.
    let mut doc = MdDoc::new("Start ");
    caret_at(&mut doc, 6);
    doc.apply(
        [Event::Format(editor_core::commands::Format::Link)],
        &NoLayout,
    );
    assert_eq!(doc.text(), "Start []()");
    doc.apply([Event::Newline { shift: false }], &NoLayout);
    assert_eq!(doc.text(), "Start ");
    assert_eq!(doc.selection(), (g(6), g(6)));

    // Caret in the empty `()` of `[]()` also removes the empty link on Return.
    let mut doc = MdDoc::new("Start []()");
    caret_at(&mut doc, 9);
    doc.apply([Event::Newline { shift: false }], &NoLayout);
    assert_eq!(doc.text(), "Start ");
    assert_eq!(doc.selection(), (g(6), g(6)));
}

#[test]
fn return_in_an_empty_list_item_ends_the_list() {
    let mut doc = MdDoc::new("- one\n- ");
    caret_at(&mut doc, 8);

    doc.apply([Event::Newline { shift: false }], &NoLayout);

    assert_eq!(doc.text(), "- one\n");
    assert_eq!(doc.selection(), (g(6), g(6)));
}

#[test]
fn backspace_deletes_the_character_before_the_caret() {
    let mut doc = MdDoc::new("abc");
    caret_at(&mut doc, 3);

    doc.apply([backspace()], &NoLayout);

    assert_eq!(doc.text(), "ab");
    assert_eq!(doc.selection(), (g(2), g(2)));
}

#[test]
fn typing_over_a_selection_replaces_it() {
    let mut doc = MdDoc::new("hello world");
    doc.apply(
        [Event::Select {
            region: Region::BetweenLocations {
                start: Location::Grapheme(g(6)),
                end: Location::Grapheme(g(11)),
            },
        }],
        &NoLayout,
    );

    type_text(&mut doc, "there");

    assert_eq!(doc.text(), "hello there");
    assert_eq!(doc.selection(), (g(11), g(11)));
}

#[test]
fn same_frame_select_then_replace_replaces_the_selected_range() {
    let mut doc = MdDoc::new("hello world");
    caret_at(&mut doc, 0);

    doc.apply(
        [
            Event::Select {
                region: Region::BetweenLocations {
                    start: Location::Grapheme(g(6)),
                    end: Location::Grapheme(g(11)),
                },
            },
            Event::Replace {
                region: Region::Selection,
                text: "there".into(),
                advance_cursor: true,
            },
        ],
        &NoLayout,
    );

    assert_eq!(doc.text(), "hello there");
    assert_eq!(doc.selection(), (g(11), g(11)));

    // Undo restores the original text in one step.
    doc.apply([Event::Undo], &NoLayout);
    assert_eq!(doc.text(), "hello world");
}

#[test]
fn same_frame_select_then_delete_removes_the_selected_range() {
    let mut doc = MdDoc::new("hello world");
    caret_at(&mut doc, 0);

    doc.apply(
        [
            Event::Select {
                region: Region::BetweenLocations {
                    start: Location::Grapheme(g(5)),
                    end: Location::Grapheme(g(11)),
                },
            },
            backspace(),
        ],
        &NoLayout,
    );

    assert_eq!(doc.text(), "hello");
    assert_eq!(doc.selection(), (g(5), g(5)));
}

#[test]
fn same_frame_type_then_select_word_then_replace_uses_fresh_text() {
    let mut doc = MdDoc::new("See the ");
    caret_at(&mut doc, 8);

    doc.apply(
        [
            Event::Replace {
                region: Region::Selection,
                text: "catalog".into(),
                advance_cursor: true,
            },
            Event::Select {
                region: Region::ToAdvance {
                    advance: Advance::Next(editor_core::input::Bound::Word),
                    backwards: true,
                    extend_selection: true,
                },
            },
            Event::Replace {
                region: Region::Selection,
                text: "guide".into(),
                advance_cursor: true,
            },
        ],
        &NoLayout,
    );

    assert_eq!(doc.text(), "See the guide");
    assert_eq!(doc.selection(), (g(13), g(13)));
}

#[test]
fn same_frame_enter_in_link_and_text_lands_after_closing_paren() {
    let mut doc = MdDoc::new("See the [catalog](https://example.com/seeds)");
    // Caret right before the closing `)`.
    caret_at(&mut doc, 43);

    doc.apply(
        [
            Event::Newline { shift: false },
            Event::Replace {
                region: Region::Selection,
                text: " first.".into(),
                advance_cursor: true,
            },
        ],
        &NoLayout,
    );

    assert_eq!(
        doc.text(),
        "See the [catalog](https://example.com/seeds) first."
    );
}

#[test]
fn same_frame_url_enter_and_text_exits_the_link() {
    let mut doc = MdDoc::new("See the [catalog]()");
    // Caret inside the empty `()`.
    caret_at(&mut doc, 18);

    doc.apply(
        [
            Event::Replace {
                region: Region::Selection,
                text: "https://example.com/seeds".into(),
                advance_cursor: true,
            },
            Event::Newline { shift: false },
            Event::Replace {
                region: Region::Selection,
                text: " first.".into(),
                advance_cursor: true,
            },
        ],
        &NoLayout,
    );

    assert_eq!(
        doc.text(),
        "See the [catalog](https://example.com/seeds) first."
    );
}

#[test]
fn same_frame_select_link_url_enter_and_text_works_in_one_batch() {
    let mut doc = MdDoc::new("See the catalog");
    caret_at(&mut doc, 15);

    doc.apply(
        [
            Event::Select {
                region: Region::ToAdvance {
                    advance: Advance::Next(editor_core::input::Bound::Word),
                    backwards: true,
                    extend_selection: true,
                },
            },
            Event::Format(editor_core::commands::Format::Link),
            Event::Replace {
                region: Region::Selection,
                text: "https://example.com/seeds".into(),
                advance_cursor: true,
            },
            Event::Newline { shift: false },
            Event::Replace {
                region: Region::Selection,
                text: " first.".into(),
                advance_cursor: true,
            },
        ],
        &NoLayout,
    );

    assert_eq!(
        doc.text(),
        "See the [catalog](https://example.com/seeds) first."
    );
}

#[test]
fn bold_wraps_the_selection_in_strong_markers() {
    let mut doc = MdDoc::new("make this bold");
    doc.apply(
        [Event::Select {
            region: Region::BetweenLocations {
                start: Location::Grapheme(g(10)),
                end: Location::Grapheme(g(14)),
            },
        }],
        &NoLayout,
    );

    doc.apply(
        [Event::ToggleStyle {
            region: Region::Selection,
            style: NodeValue::Strong,
        }],
        &NoLayout,
    );

    assert_eq!(doc.text(), "make this **bold**");
}

#[test]
fn undo_takes_back_the_typing() {
    let mut doc = MdDoc::new("note");
    caret_at(&mut doc, 4);
    type_text(&mut doc, "s");

    doc.apply([Event::Undo], &NoLayout);

    assert_eq!(doc.text(), "note");
    assert_eq!(doc.selection(), (g(4), g(4)));
}

fn vertical(lines: usize, backwards: bool, extend_selection: bool) -> Event {
    Event::Select {
        region: Region::ToAdvance {
            advance: Advance::By(Increment::Lines(lines)),
            backwards,
            extend_selection,
        },
    }
}

#[test]
fn up_and_down_step_over_source_lines_and_hold_the_column() {
    // Columns: "first line" is 10 graphemes, "ab" 2, "third line" 10.
    let mut doc = MdDoc::new("first line\nab\nthird line");
    caret_at(&mut doc, 7);

    doc.apply([vertical(1, false, false)], &NoLayout);
    assert_eq!(
        doc.selection(),
        (g(13), g(13)),
        "clamped to the end of \"ab\""
    );

    doc.apply([vertical(1, false, false)], &NoLayout);
    assert_eq!(doc.selection(), (g(21), g(21)), "back to column 7");

    doc.apply([vertical(2, true, false)], &NoLayout);
    assert_eq!(doc.selection(), (g(7), g(7)));
}

#[test]
fn moving_past_the_first_or_last_line_lands_on_the_document_edge() {
    let mut doc = MdDoc::new("one\ntwo");
    caret_at(&mut doc, 5);

    doc.apply([vertical(1, false, false)], &NoLayout);
    assert_eq!(doc.selection(), (g(7), g(7)));

    doc.apply([vertical(50, true, false)], &NoLayout);
    assert_eq!(doc.selection(), (g(0), g(0)));
}

#[test]
fn shift_down_selects_to_the_same_column_on_the_next_line() {
    let mut doc = MdDoc::new("alpha\nbravo\n");
    caret_at(&mut doc, 2);

    doc.apply([vertical(1, false, true)], &NoLayout);

    assert_eq!(doc.selection(), (g(2), g(8)));
}

#[test]
fn typing_over_a_selection_made_leftward_replaces_it() {
    let mut doc = MdDoc::new("one two three");
    doc.apply(
        [Event::Select {
            region: Region::BetweenLocations {
                start: Location::Grapheme(g(7)),
                end: Location::Grapheme(g(4)),
            },
        }],
        &NoLayout,
    );

    type_text(&mut doc, "2");

    assert_eq!(doc.text(), "one 2 three");
    assert_eq!(doc.selection(), (g(5), g(5)));
}

fn select(doc: &mut MdDoc, start: usize, end: usize) {
    doc.apply(
        [Event::Select {
            region: Region::BetweenLocations {
                start: Location::Grapheme(g(start)),
                end: Location::Grapheme(g(end)),
            },
        }],
        &NoLayout,
    );
}

fn insert(doc: &mut MdDoc, text: &str) {
    doc.apply(
        [Event::Replace {
            region: Region::Selection,
            text: text.into(),
            advance_cursor: true,
        }],
        &NoLayout,
    );
}

fn underline() -> Event {
    Event::ToggleStyle {
        region: Region::Selection,
        style: NodeValue::Underline,
    }
}

#[test]
fn underline_wraps_the_selection_in_u_tags_and_unwraps_it_again() {
    let mut doc = MdDoc::new("make this line");
    select(&mut doc, 10, 14);

    doc.apply([underline()], &NoLayout);
    assert_eq!(doc.text(), "make this <u>line</u>");
    assert_eq!(doc.selection(), (g(13), g(17)));

    // The tags around the selection come off again.
    doc.apply([underline()], &NoLayout);
    assert_eq!(doc.text(), "make this line");
    assert_eq!(doc.selection(), (g(10), g(14)));
}

#[test]
fn underline_unwraps_a_selection_that_holds_its_tags() {
    let mut doc = MdDoc::new("make this <u>line</u>");
    select(&mut doc, 10, 21);

    doc.apply([underline()], &NoLayout);

    assert_eq!(doc.text(), "make this line");
    assert_eq!(doc.selection(), (g(10), g(14)));
}

#[test]
fn underline_at_the_caret_leaves_the_caret_between_new_tags() {
    let mut doc = MdDoc::new("text ");
    caret_at(&mut doc, 5);

    doc.apply([underline()], &NoLayout);
    assert_eq!(doc.text(), "text <u></u>");
    assert_eq!(doc.selection(), (g(8), g(8)));

    type_text(&mut doc, "u");
    assert_eq!(doc.text(), "text <u>u</u>");
}

/// Records a save the way the app does once the file holds the text.
fn save(doc: &mut MdDoc) {
    let version = doc.buffer.current.seq;
    let text = doc.text().to_owned();
    doc.buffer.saved(version, text.clone());
    // The app hands the editor the file it wrote; nothing merges.
    doc.buffer.reload(text);
    doc.buffer.update();
}

#[test]
fn undo_and_redo_step_through_edits_across_saves() {
    let mut doc = MdDoc::new("note\n");
    caret_at(&mut doc, 4);

    insert(&mut doc, " one");
    save(&mut doc);
    insert(&mut doc, " two");
    save(&mut doc);

    doc.apply([Event::Undo], &NoLayout);
    assert_eq!(doc.text(), "note one\n");
    doc.apply([Event::Undo], &NoLayout);
    assert_eq!(doc.text(), "note\n");
    save(&mut doc);

    doc.apply([Event::Redo], &NoLayout);
    assert_eq!(doc.text(), "note one\n");
    save(&mut doc);
    doc.apply([Event::Redo], &NoLayout);
    assert_eq!(doc.text(), "note one two\n");
    assert!(!doc.buffer.can_redo());
}
