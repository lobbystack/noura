//! The editor draws Obsidian-style syntax: callouts labeled with their type,
//! comments hidden and `<u>` tags hidden away from the caret, and tags and
//! block IDs as written.

use crate::support;
use editor_core::offset_types::Grapheme;
use editor_egui::resolvers::{EmbeddedNote, LinkResolver, LinkState, OpenedLink, ResolvedLink};
use support::{caret_at, drawn_in_place, drew_text, editor, find, harness, hid_text};

const CALLOUT: &str = "intro\n\n> [!warning]- Careful now\n> body text\n\nafter\n";

#[test]
fn a_callout_draws_its_label_in_place_of_its_markers() {
    let harness = harness(CALLOUT);
    let editor = editor(&harness);

    assert_eq!(drawn_in_place(editor), vec!["Warning".to_string()]);
    assert!(hid_text(editor, find(editor, "[!warning]-")));
    assert!(hid_text(editor, find(editor, "> [!")));
    let quote = find(editor, "> body").0;
    assert!(hid_text(editor, (quote, quote + 2)));
    assert!(drew_text(editor, find(editor, "Careful now")));
    assert!(drew_text(editor, find(editor, "body text")));
}

#[test]
fn a_callout_draws_its_source_while_the_caret_is_inside() {
    let mut harness = harness(CALLOUT);
    let body = find(editor(&harness), "body");
    caret_at(&mut harness, Grapheme(body.0.0 + 2));
    let editor = editor(&harness);

    assert!(drawn_in_place(editor).is_empty());
    assert!(drew_text(editor, find(editor, "[!warning]- Careful now")));
    assert!(drew_text(editor, find(editor, "> body")));
}

#[test]
fn comments_and_underline_tags_hide_away_from_the_caret() {
    let mut harness = harness("intro\n\nbefore %%secret **bold**%% and <u>under</u> after\n");
    let comment = find(editor(&harness), "%%secret **bold**%%");
    {
        let editor = editor(&harness);
        assert!(hid_text(editor, comment));
        assert!(hid_text(editor, find(editor, "<u>")));
        assert!(hid_text(editor, find(editor, "</u>")));
        for shown in ["before ", " and ", "under", " after"] {
            assert!(drew_text(editor, find(editor, shown)), "{shown:?}");
        }
    }

    caret_at(&mut harness, Grapheme(comment.0.0 + 4));
    let editor = editor(&harness);
    assert!(drew_text(editor, find(editor, "%%secret ")));
    assert!(drew_text(editor, find(editor, "bold")));
}

/// Knows one note, `Other note`.
struct OneNote;

impl LinkResolver for OneNote {
    fn resolve_link(&self, _url: &str) -> Option<ResolvedLink> {
        None
    }

    fn resolve_wikilink(&self, title: &str) -> Option<String> {
        (title == "Other note").then(|| "Other note.md".into())
    }

    fn link_state(&self, _url: &str) -> LinkState {
        LinkState::Normal
    }

    fn wikilink_state(&self, title: &str) -> LinkState {
        match self.resolve_wikilink(title) {
            Some(_) => LinkState::Normal,
            None => LinkState::Broken {
                message: "missing".into(),
            },
        }
    }

    fn embed(&self, target: &str) -> Option<EmbeddedNote> {
        self.resolve_wikilink(target).map(|path| EmbeddedNote {
            path,
            title: "Other note".into(),
            text: "What the other note says.".into(),
        })
    }
}

const EMBEDS: &str =
    "intro\n\n![[Other note]]\n\nprose ![[Other note|alias]] and ![[Missing]] tail\n";

#[test]
fn a_note_embed_alone_on_its_line_draws_as_a_block_and_others_as_links() {
    let harness = support::harness_with(EMBEDS, |editor| {
        editor.set_link_resolver(Box::new(OneNote));
    });
    let editor = editor(&harness);

    assert_eq!(
        drawn_in_place(editor),
        vec![
            "Other note".to_string(),
            "What the other note says.".to_string(),
            "alias".to_string(),
            "Missing".to_string(),
        ]
    );
    for hidden in ["![[Other note]]", "![[Other note|alias]]", "![[Missing]]"] {
        assert!(hid_text(editor, find(editor, hidden)), "{hidden:?}");
    }
    // As a link is, for a quiet color alone wouldn't say it's one.
    for link in ["alias", "Missing"] {
        let spans = editor.painted_spans();
        let span = spans.iter().find(|span| span.text == link).unwrap();
        assert!(span.underlined, "{link:?}");
    }
    assert_eq!(editor.text(), EMBEDS, "drawing an embed writes nothing");
}

/// Answers `![[Soup]]` with a note that uses everyday Markdown and embeds
/// itself.
struct Soup;

const SOUP: &str = "# Weeknight soup\n\nServes **four** with [[Bread]].\n\n- [x] Chop onions\n- [ ] \
                    Boil water\n\n> Better the next day.\n\n`salt`\n\n```\nlet minutes = 30;\n```\n\n\
                    ![[Soup]]\n";

impl LinkResolver for Soup {
    fn resolve_link(&self, _url: &str) -> Option<ResolvedLink> {
        None
    }

    fn resolve_wikilink(&self, title: &str) -> Option<String> {
        Some(format!("{title}.md"))
    }

    fn link_state(&self, _url: &str) -> LinkState {
        LinkState::Normal
    }

    fn wikilink_state(&self, _title: &str) -> LinkState {
        LinkState::Normal
    }

    fn embed(&self, _target: &str) -> Option<EmbeddedNote> {
        Some(EmbeddedNote {
            path: "Kitchen/Soup.md".into(),
            title: "Soup".into(),
            text: SOUP.into(),
        })
    }
}

const DINNER: &str = "intro\n\n![[Soup]]\n\nlast\n";

fn dinner() -> support::EditorHarness {
    support::harness_with(DINNER, |editor| {
        editor.set_link_resolver(Box::new(Soup));
    })
}

#[test]
fn an_embedded_note_draws_formatted() {
    let harness = dinner();
    let editor = editor(&harness);
    let spans = editor.painted_spans();
    let span = |text: &str| {
        spans
            .iter()
            .find(|span| span.glyphs && span.text.contains(text))
            .unwrap_or_else(|| panic!("{text:?} drew nothing: {spans:#?}"))
    };

    // The text draws without its Markdown syntax.
    let drawn: String = drawn_in_place(editor).join(" ");
    for syntax in ["# ", "**", "[[", "[x]", "[ ]", "> ", "`", "- "] {
        assert!(!drawn.contains(syntax), "{syntax:?} shows in {drawn:?}");
    }
    let body = span("Serves");
    assert!(span("Weeknight").rect.height() > body.rect.height());
    assert!(span("Bread").underlined && span("Bread").color != body.color);
    // List items, quotes and code stand in from the text around them.
    for inside in ["Chop", "Better", "minutes"] {
        assert!(
            span(inside).rect.left() > body.rect.left(),
            "{inside:?} isn't set in"
        );
    }
    // The block takes the room its text needs.
    assert!(span("last").rect.top() > span("minutes").rect.bottom());
    assert_eq!(editor.text(), DINNER, "drawing an embed writes nothing");
}

#[test]
fn an_embedded_note_s_title_stands_apart_from_its_text() {
    let plain = support::harness_with("intro\n\n![[Other note]]\n\nlast\n", |editor| {
        editor.set_link_resolver(Box::new(OneNote));
    });
    for (harness, title, first) in [(dinner(), "Soup", "Weeknight"), (plain, "Other", "What")] {
        let editor = editor(&harness);
        let spans = editor.painted_spans();
        let rect = |text: &str| {
            let span = spans.iter().find(|span| span.text.contains(text));
            span.unwrap_or_else(|| panic!("{text:?} drew nothing")).rect
        };
        let gap = rect(first).top() - rect(title).bottom();
        let blocks = editor.edit.renderer.layout.block_spacing;
        assert!(
            (gap - blocks).abs() < 1.0,
            "{first:?} is {gap} under the title"
        );
    }
}

#[test]
fn a_note_that_embeds_itself_draws_once_with_a_link_to_itself() {
    let harness = dinner();
    let drawn = drawn_in_place(editor(&harness)).join(" ");

    assert_eq!(drawn.matches("Weeknight").count(), 1, "{drawn}");
    // The block's title, and the embed inside it as a link.
    assert_eq!(drawn.matches("Soup").count(), 2, "{drawn}");
}

#[test]
fn a_click_in_an_embedded_note_shows_its_source_and_changes_nothing() {
    for inside in ["Chop", "Serves", "minutes"] {
        let mut harness = dinner();
        let span = editor(&harness)
            .painted_spans()
            .into_iter()
            .find(|span| span.glyphs && span.text.contains(inside))
            .unwrap();
        // The box of a task, or the text itself.
        let at = match inside {
            "Chop" => span.rect.left_center() - egui::vec2(13.0, 0.0),
            _ => span.rect.center(),
        };
        harness.hover_at(at);
        harness.run_steps(2);
        harness.drag_at(at);
        harness.run_steps(1);
        harness.drop_at(at);
        harness.run_steps(3);

        let editor = editor(&harness);
        assert_eq!(editor.text(), DINNER, "{inside:?}");
        assert!(drew_text(editor, find(editor, "![[Soup]]")), "{inside:?}");
    }
}

/// Click `button` on `text`, drawn in the embedded note, with `modifiers`
/// held: the links the editor says it opened, and the text it leaves.
fn click_in_embed(
    text: &str,
    button: egui::PointerButton,
    modifiers: egui::Modifiers,
) -> (Vec<OpenedLink>, String) {
    use std::{cell::RefCell, rc::Rc};

    let opened = Rc::new(RefCell::new(Vec::new()));
    let reported = Rc::clone(&opened);
    let mut harness: support::EditorHarness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(|ctx| {
            editor_egui::register_font_system(ctx, editor_egui::fonts::default_font_database());
        })
        .build_ui_state(
            move |ui, editor: &mut Option<editor_egui::Editor>| {
                let editor = editor.get_or_insert_with(|| {
                    let config = editor_egui::MdConfig::default();
                    let mut editor = editor_egui::Editor::new(ui.ctx(), DINNER, config);
                    editor.set_link_resolver(Box::new(Soup));
                    editor
                });
                reported.borrow_mut().extend(editor.show(ui).opened_links);
            },
            None,
        );
    harness.run_steps(2);
    // The block's title comes before its text.
    let spans = editor(&harness).painted_spans();
    let span = spans.iter().rfind(|span| span.text.contains(text)).unwrap();
    let pos = span.rect.center();
    harness.event(egui::Event::PointerMoved(pos));
    harness.event(egui::Event::ModifiersChanged(modifiers));
    harness.run_steps(3);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        });
        harness.run_steps(2);
    }
    let text = editor(&harness).text().to_owned();
    drop(harness);
    (Rc::try_unwrap(opened).unwrap().into_inner(), text)
}

#[test]
fn a_click_on_a_link_in_an_embedded_note_opens_it_from_that_note() {
    use egui::{Modifiers, PointerButton};

    // `Soup` is the embed inside the embedded note, which draws as a link.
    for target in ["Bread", "Soup"] {
        for (button, modifiers, new_tab) in [
            (PointerButton::Primary, Modifiers::NONE, false),
            (PointerButton::Primary, Modifiers::COMMAND, true),
            (PointerButton::Middle, Modifiers::NONE, true),
        ] {
            let (opened, text) = click_in_embed(target, button, modifiers);
            let link = OpenedLink {
                target: target.into(),
                wikilink: true,
                new_tab,
                from: Some("Kitchen/Soup.md".into()),
            };
            assert_eq!(opened, [link], "{target:?}, {button:?}, {modifiers:?}");
            assert_eq!(text, DINNER);
        }
    }
}

#[test]
fn tags_and_block_ids_draw_as_written() {
    let harness = harness("intro\n\nA #tag and #nested/tag here ^block-1\n");
    let editor = editor(&harness);

    for shown in ["#tag", "#nested/tag", "^block-1"] {
        assert!(drew_text(editor, find(editor, shown)), "{shown:?}");
    }
}

#[test]
fn leading_dividers_with_frontmatter_disabled_draw_as_dividers() {
    const BODY: &str = "---\n\nFirst passage\n\n---\n\nSecond passage\n";
    let mut harness: support::EditorHarness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(|ctx| {
            editor_egui::register_font_system(ctx, editor_egui::fonts::default_font_database());
        })
        .build_ui_state(
            move |ui, editor: &mut Option<editor_egui::Editor>| {
                editor
                    .get_or_insert_with(|| {
                        let config = editor_egui::MdConfig {
                            frontmatter: false,
                            ..editor_egui::MdConfig::default()
                        };
                        editor_egui::Editor::new(ui.ctx(), BODY, config)
                    })
                    .show(ui);
            },
            None,
        );
    harness.run_steps(2);
    let second = find(editor(&harness), "Second passage").0;
    caret_at(&mut harness, second);

    let editor = editor(&harness);
    assert_eq!(editor.edit.renderer.doc.bounds.frontmatter, None);
    assert!(
        editor.edit.renderer.block_bg_shapes.is_empty(),
        "dividers should not paint a code block background"
    );
    assert!(hid_text(editor, (Grapheme(0), Grapheme(3))));
    assert!(drew_text(editor, find(editor, "First passage")));
    assert!(drew_text(editor, find(editor, "Second passage")));
    assert_eq!(editor.text(), BODY);
}

#[test]
fn typing_a_frontmatter_property_letter_by_letter_keeps_frontmatter_while_drawing() {
    use editor_core::constructs::ConstructKind;
    use editor_egui::input::{Event, Region};

    const INITIAL: &str = "---\ntitle: Plan\n---\n\nBody\n";
    let mut harness = harness(INITIAL);
    let insert_at = Grapheme(INITIAL.find("\n---").unwrap());
    caret_at(&mut harness, insert_at);

    let mut typed = String::new();
    for ch in "\nstatus: open".chars() {
        typed.push(ch);
        support::editor_mut(&mut harness).push_event(Event::Replace {
            region: Region::Selection,
            text: ch.to_string(),
            advance_cursor: true,
        });
        harness.run_steps(1);

        let editor = support::editor_mut(&mut harness);
        let current = editor.text().to_owned();
        let close_end = current.find("\n---").unwrap() + 4;
        let expected = (Grapheme(0), Grapheme(close_end));
        assert_eq!(
            editor.edit.renderer.doc.bounds.frontmatter,
            Some(expected),
            "frontmatter lost after typing {typed:?}: {current:?}"
        );
        let constructs = editor.edit.renderer.doc.constructs();
        assert_eq!(
            constructs.first().map(|c| (c.kind, c.range)),
            Some((ConstructKind::Frontmatter, expected)),
            "frontmatter construct changed after typing {typed:?}: {constructs:?}"
        );
        assert!(
            !constructs
                .iter()
                .any(|c| matches!(c.kind, ConstructKind::Heading { .. })),
            "flashed into a heading after typing {typed:?}: {constructs:?}"
        );
    }

    assert_eq!(
        editor(&harness).text(),
        "---\ntitle: Plan\nstatus: open\n---\n\nBody\n"
    );
}
