//! The editor's toolbars, find bar and editing keys in an egui frame
//! driven by `egui_kittest`, read through the accessibility tree.

use editor_core::offset_types::Grapheme;
use editor_egui::input::{Event, Location, Region};
use editor_egui::{Editor, MdConfig};
use egui::accesskit::{Role, Toggled};
use egui::os::OperatingSystem;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

type EditorHarness = Harness<'static, Option<Editor>>;

/// A harness showing an editor with its toolbars on `text`, on Windows so
/// shortcuts read as `Ctrl+B`.
fn harness(text: &'static str) -> EditorHarness {
    harness_wide(text, 900.0)
}

/// [`harness`], in a window `width` wide.
fn harness_wide(text: &'static str, width: f32) -> EditorHarness {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(width, 600.0))
        .with_os(OperatingSystem::Windows)
        .with_context_setup(|ctx| {
            editor_egui::register_font_system(ctx, editor_egui::fonts::default_font_database());
        })
        .build_ui_state(
            move |ui, editor: &mut Option<Editor>| {
                editor
                    .get_or_insert_with(|| {
                        let config = MdConfig {
                            toolbar: true,
                            ..MdConfig::default()
                        };
                        Editor::new(ui.ctx(), text, config)
                    })
                    .show(ui);
            },
            None,
        );
    harness.run_steps(2);
    harness
}

fn editor(harness: &EditorHarness) -> &Editor {
    harness
        .state()
        .as_ref()
        .expect("the first frame created it")
}

fn editor_mut(harness: &mut EditorHarness) -> &mut Editor {
    harness
        .state_mut()
        .as_mut()
        .expect("the first frame created it")
}

fn text(harness: &EditorHarness) -> String {
    editor(harness).text().to_owned()
}

/// Selects `from..to` with the caret at `to`, and runs the frames that
/// show it.
fn select(harness: &mut EditorHarness, from: usize, to: usize) {
    editor_mut(harness).push_event(Event::Select {
        region: Region::BetweenLocations {
            start: Location::Grapheme(Grapheme(from)),
            end: Location::Grapheme(Grapheme(to)),
        },
    });
    harness.run_steps(2);
}

fn press(harness: &mut EditorHarness, modifiers: Modifiers, key: Key) {
    harness.key_press_modifiers(modifiers, key);
    harness.run_steps(2);
}

fn toggled(harness: &EditorHarness, label: &str) -> Option<Toggled> {
    harness.get_by_label(label).accesskit_node().toggled()
}

fn click(harness: &mut EditorHarness, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(2);
}

const TOOLBAR: [&str; 13] = [
    "Bold",
    "Italic",
    "Underline",
    "Strikethrough",
    "Link",
    "Quote",
    "Inline code",
    "Bulleted list",
    "Numbered list",
    "Checklist",
    "Undo",
    "Redo",
    "Find",
];

#[test]
fn the_toolbar_offers_every_command_with_plain_accessible_names() {
    let harness = harness("plain text\n");

    let toolbar = harness.get_by_role_and_label(Role::Toolbar, "Formatting");
    toolbar.get_by_label("Paragraph style");
    for label in TOOLBAR {
        toolbar.get_by_label(label);
    }
}

#[test]
fn toolbar_buttons_show_pressed_states_that_follow_the_selection() {
    let mut harness = harness("a **bold** word\n\n- [ ] task\n");

    select(&mut harness, 5, 7);
    let formatting = harness.get_by_role_and_label(Role::Toolbar, "Formatting");
    assert_eq!(
        formatting.get_by_label("Bold").accesskit_node().toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        formatting.get_by_label("Italic").accesskit_node().toggled(),
        Some(Toggled::False)
    );
    assert_eq!(
        formatting
            .get_by_label("Checklist")
            .accesskit_node()
            .toggled(),
        Some(Toggled::False)
    );
    // Undo, redo and find are actions, not formats.
    assert_eq!(
        formatting.get_by_label("Undo").accesskit_node().toggled(),
        None
    );
    let selection = harness.get_by_role_and_label(Role::Toolbar, "Selection formatting");
    assert_eq!(
        selection.get_by_label("Bold").accesskit_node().toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        selection.get_by_label("Italic").accesskit_node().toggled(),
        Some(Toggled::False)
    );

    select(&mut harness, 24, 24);
    assert_eq!(toggled(&harness, "Bold"), Some(Toggled::False));
    assert_eq!(toggled(&harness, "Checklist"), Some(Toggled::True));
}

#[test]
fn toolbar_buttons_format_the_selection_and_undo_and_redo_step_through_it() {
    let mut harness = harness("make this bold\n");
    select(&mut harness, 10, 14);

    harness
        .get_by_role_and_label(Role::Toolbar, "Formatting")
        .get_by_label("Bold")
        .click();
    harness.run_steps(2);
    assert_eq!(text(&harness), "make this **bold**\n");
    assert_eq!(
        harness
            .get_by_role_and_label(Role::Toolbar, "Formatting")
            .get_by_label("Bold")
            .accesskit_node()
            .toggled(),
        Some(Toggled::True)
    );
    assert!(
        editor(&harness).focused(&harness.ctx),
        "the text keeps the keyboard"
    );

    click(&mut harness, "Undo");
    assert_eq!(text(&harness), "make this bold\n");
    click(&mut harness, "Redo");
    assert_eq!(text(&harness), "make this **bold**\n");
}

#[test]
fn the_paragraph_style_menu_shows_and_sets_the_line_style() {
    let mut harness = harness("## Section\n");
    select(&mut harness, 5, 5);
    assert_eq!(
        harness.get_by_label("Paragraph style").value().as_deref(),
        Some("Heading 2")
    );

    harness.get_by_label("Paragraph style").click();
    harness.run_steps(2);
    harness.get_by_label("Heading 1").click();
    harness.run_steps(2);

    assert_eq!(text(&harness), "# Section\n");
}

/// Beside a side panel, the note is narrow: no button covers another, and
/// Undo, Redo and Find stay on one row.
#[test]
fn the_toolbar_s_buttons_never_overlap() {
    for width in (300..700).step_by(7) {
        let harness = harness_wide("Some text.\n", width as f32);
        let toolbar = harness.get_by_role_and_label(Role::Toolbar, "Formatting");
        let mut rects: Vec<(String, egui::Rect)> = toolbar
            .query_all(egui_kittest::kittest::By::new().role(Role::Button))
            .map(|button| {
                let name = button.accesskit_node().label().unwrap_or_default();
                (name, button.rect())
            })
            .collect();
        let style = toolbar.get_by_role_and_label(Role::ComboBox, "Paragraph style");
        rects.push(("Paragraph style".to_owned(), style.rect()));
        let row = |tool: &str| {
            let (_, rect) = rects.iter().find(|(name, _)| name == tool).unwrap();
            rect.center().y
        };
        for tool in ["Redo", "Find"] {
            assert!(
                (row("Undo") - row(tool)).abs() < 1.0,
                "Undo and {tool} at {width}: {rects:?}"
            );
        }
        for (index, (name, rect)) in rects.iter().enumerate() {
            for (other, covered) in &rects[..index] {
                let shared = rect.intersect(*covered);
                assert!(
                    shared.width() <= 0.5 || shared.height() <= 0.5,
                    "{name} covers {other} at {width}: {rect:?}, {covered:?}"
                );
            }
        }
    }
}

/// Mod-K links only a selection, so Link names its keys only then.
#[test]
fn link_names_its_keys_while_text_is_selected() {
    let mut harness = harness("one two three\n");
    let hover = |harness: &mut EditorHarness| {
        harness
            .get_by_role_and_label(Role::Toolbar, "Formatting")
            .get_by_label("Link")
            .hover();
        harness.run_steps(60);
        harness.query_by_label("Link (Ctrl+K)").is_some()
    };
    select(&mut harness, 4, 4);
    assert!(!hover(&mut harness));
    select(&mut harness, 4, 7);
    assert!(hover(&mut harness));
}

#[test]
fn a_selection_shows_its_own_toolbar() {
    let mut harness = harness("one two three\n");
    select(&mut harness, 4, 4);
    assert!(harness.query_by_label("Selection formatting").is_none());

    select(&mut harness, 4, 7);
    let selection = harness.get_by_role_and_label(Role::Toolbar, "Selection formatting");
    for label in ["Bold", "Italic", "Underline", "Strikethrough", "Link"] {
        selection.get_by_label(label);
    }

    selection.get_by_label("Italic").click();
    harness.run_steps(2);
    assert_eq!(text(&harness), "one *two* three\n");
}

#[test]
fn the_selection_toolbar_hides_while_an_input_method_composes() {
    let mut harness = harness("one two three\n");
    select(&mut harness, 4, 7);
    harness.get_by_role_and_label(Role::Toolbar, "Selection formatting");

    harness.event(egui::Event::Ime(egui::ImeEvent::Preedit {
        text: "に".into(),
        active_range_chars: None,
    }));
    harness.run_steps(2);
    assert!(harness.query_by_label("Selection formatting").is_none());

    harness.event(egui::Event::Ime(egui::ImeEvent::Preedit {
        text: String::new(),
        active_range_chars: None,
    }));
    harness.run_steps(2);
    harness.get_by_role_and_label(Role::Toolbar, "Selection formatting");
}

/// Opening find mid-composition moves the keyboard to the query, and the
/// input method drops its marked text there; the editor ends the
/// composition, so the toolbar shows again once the keyboard comes back.
#[test]
fn the_selection_toolbar_shows_again_after_find_interrupts_a_composition() {
    let mut harness = harness("one two three\n");
    select(&mut harness, 4, 7);
    harness.event(egui::Event::Ime(egui::ImeEvent::Preedit {
        text: "に".into(),
        active_range_chars: None,
    }));
    harness.run_steps(2);
    assert!(harness.query_by_label("Selection formatting").is_none());

    press(&mut harness, Modifiers::COMMAND, Key::F);
    assert!(harness.get_by_label("Find in note").is_focused());
    assert!(editor(&harness).edit.renderer.doc.composition().is_none());

    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(editor(&harness).focused(&harness.ctx));
    assert_eq!(editor(&harness).selection(), (Grapheme(4), Grapheme(7)));
    assert_eq!(text(&harness), "one two three\n");
    harness.get_by_role_and_label(Role::Toolbar, "Selection formatting");
}

#[test]
fn the_selection_toolbar_hides_during_a_pointer_drag() {
    let mut harness = harness("alpha beta gamma delta\n");
    let spans = editor(&harness).painted_spans();
    let row = spans
        .iter()
        .find(|span| span.glyphs)
        .expect("the text was drawn")
        .rect;
    let start = egui::pos2(row.left() + 2.0, row.center().y);
    let end = egui::pos2(row.left() + 80.0, row.center().y);

    harness.hover_at(start);
    harness.run_steps(1);
    harness.drag_at(start);
    harness.run_steps(1);
    harness.hover_at(end);
    harness.run_steps(2);
    assert!(
        harness.query_by_label("Selection formatting").is_none(),
        "hidden while the pointer drags"
    );

    harness.drop_at(end);
    harness.run_steps(2);
    assert!(
        !editor(&harness)
            .selection()
            .0
            .eq(&editor(&harness).selection().1)
    );
    harness.get_by_role_and_label(Role::Toolbar, "Selection formatting");
}

#[test]
fn shortcuts_format_the_text() {
    let mut harness = harness("word\n");
    select(&mut harness, 0, 4);

    press(&mut harness, Modifiers::COMMAND, Key::B);
    assert_eq!(text(&harness), "**word**\n");
    press(&mut harness, Modifiers::COMMAND, Key::B);
    press(&mut harness, Modifiers::COMMAND, Key::U);
    assert_eq!(text(&harness), "<u>word</u>\n");
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    press(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::X);
    assert_eq!(text(&harness), "~~word~~\n");
    press(&mut harness, Modifiers::COMMAND, Key::Y);
    assert_eq!(text(&harness), "~~word~~\n", "nothing left to redo");
    press(&mut harness, Modifiers::COMMAND | Modifiers::ALT, Key::Num2);
    assert_eq!(text(&harness), "## ~~word~~\n");
}

#[test]
fn mod_enter_checks_a_task_and_a_click_on_its_box_unchecks_it() {
    let mut harness = harness("intro\n\n- [ ] write the plan\n");
    select(&mut harness, 12, 12);

    press(&mut harness, Modifiers::COMMAND, Key::Enter);
    assert_eq!(text(&harness), "intro\n\n- [x] write the plan\n");

    // With the caret back in the first line, the box draws; a click on it
    // flips the task again.
    select(&mut harness, 0, 0);
    let write = 13;
    let span = editor(&harness)
        .painted_spans()
        .into_iter()
        .find(|span| span.glyphs && span.source_range.0.0 <= write && write < span.source_range.1.0)
        .expect("the task's text was drawn");
    let checkbox = egui::pos2(
        span.rect.left() - span.rect.height() * 0.6,
        span.rect.center().y,
    );
    harness.hover_at(checkbox);
    harness.run_steps(1);
    harness.drag_at(checkbox);
    harness.run_steps(1);
    harness.drop_at(checkbox);
    harness.run_steps(2);

    assert_eq!(text(&harness), "intro\n\n- [ ] write the plan\n");
}

#[test]
fn tab_outside_a_list_moves_the_keyboard_out_of_the_text() {
    let mut harness = harness("- a\n- b\n\nplain\n");
    select(&mut harness, 7, 7);
    press(&mut harness, Modifiers::NONE, Key::Tab);
    assert_eq!(text(&harness), "- a\n  - b\n\nplain\n");
    assert!(editor(&harness).focused(&harness.ctx));

    select(&mut harness, 13, 13);
    press(&mut harness, Modifiers::NONE, Key::Tab);
    assert_eq!(text(&harness), "- a\n  - b\n\nplain\n");
    assert!(!editor(&harness).focused(&harness.ctx));
}

#[test]
fn find_opens_with_the_selection_and_steps_through_matches() {
    let mut harness = harness("beta alpha beta gamma beta\n");
    select(&mut harness, 0, 4);

    press(&mut harness, Modifiers::COMMAND, Key::F);
    let field = harness.get_by_label("Find in note");
    assert_eq!(field.value().as_deref(), Some("beta"));
    assert!(field.is_focused());
    harness.get_by_role_and_label(Role::Status, "1/3");
    let prev_x = harness.get_by_label("Previous match").rect().left();
    let next_x = harness.get_by_label("Next match").rect().left();
    let close_x = harness.get_by_label("Close").rect().left();
    for label in [
        "Previous match",
        "Next match",
        "Close",
        "Replace with",
        "Replace",
        "Replace all",
    ] {
        harness.get_by_label(label);
    }

    // Match count status uses a fixed min-width so adjacent controls never shift.
    assert_eq!(harness.get_by_label("Find in note").rect().height(), 28.0);
    assert_eq!(harness.get_by_label("Replace with").rect().height(), 28.0);
    assert_eq!(harness.get_by_label("Previous match").rect().height(), 28.0);
    assert_eq!(harness.get_by_label("Replace").rect().height(), 28.0);
    assert_eq!(harness.get_by_label("Replace all").rect().height(), 28.0);

    press(&mut harness, Modifiers::NONE, Key::Enter);
    harness.get_by_role_and_label(Role::Status, "2/3");
    assert_eq!(harness.get_by_label("Previous match").rect().left(), prev_x);
    assert_eq!(harness.get_by_label("Next match").rect().left(), next_x);
    assert_eq!(harness.get_by_label("Close").rect().left(), close_x);
    press(&mut harness, Modifiers::SHIFT, Key::Enter);
    press(&mut harness, Modifiers::SHIFT, Key::Enter);
    harness.get_by_role_and_label(Role::Status, "3/3");
    click(&mut harness, "Next match");
    harness.get_by_role_and_label(Role::Status, "1/3");

    // Escape closes the bar and hands the keyboard back with the match
    // selected.
    press(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(harness.query_by_label("Find in note").is_none());
    assert!(editor(&harness).focused(&harness.ctx));
    assert_eq!(editor(&harness).selection(), (Grapheme(0), Grapheme(4)));
}

#[test]
fn typing_a_query_counts_literal_matches() {
    let mut harness = harness("a.b axb A.B\n");
    press(&mut harness, Modifiers::COMMAND, Key::F);

    harness.get_by_label("Find in note").type_text("a.b");
    harness.run_steps(2);
    harness.get_by_role_and_label(Role::Status, "1/2");
    let prev_x = harness.get_by_label("Previous match").rect().left();

    harness.get_by_label("Find in note").type_text("z");
    harness.run_steps(2);
    harness.get_by_role_and_label(Role::Status, "No results");
    assert_eq!(harness.get_by_label("Previous match").rect().left(), prev_x);
}

#[test]
fn replace_and_replace_all_change_the_matches() {
    let mut harness = harness("cat dog cat dog cat\n");
    select(&mut harness, 0, 3);
    press(&mut harness, Modifiers::COMMAND, Key::F);

    harness.get_by_label("Replace with").focus();
    harness.run_steps(1);
    harness.get_by_label("Replace with").type_text("cow");
    harness.run_steps(1);
    click(&mut harness, "Replace");
    assert_eq!(text(&harness), "cow dog cat dog cat\n");
    harness.get_by_label("1/2");

    click(&mut harness, "Replace all");
    assert_eq!(text(&harness), "cow dog cow dog cow\n");
    harness.get_by_label("No results");

    // Replace all undoes in one step.
    press(&mut harness, Modifiers::NONE, Key::Escape);
    press(&mut harness, Modifiers::COMMAND, Key::Z);
    assert_eq!(text(&harness), "cow dog cat dog cat\n");
}

/// Asserts that the node `role` labeled `label` has bounds, so a screen
/// reader can locate it, and that they hold its control labeled `control`.
#[track_caller]
fn assert_bounds_hold(harness: &EditorHarness, role: Role, label: &str, control: &str) {
    let node = harness.get_by_role_and_label(role, label);
    assert!(
        node.accesskit_node().bounding_box().is_some(),
        "{label} has no bounds"
    );
    let inside = node.get_by_label(control).rect();
    assert!(
        node.rect().contains_rect(inside),
        "{label} at {:?} doesn't hold {control} at {inside:?}",
        node.rect()
    );
}

#[test]
fn the_toolbars_and_the_find_bar_have_bounds_around_their_controls() {
    let mut harness = harness("beta alpha beta\n");
    assert_bounds_hold(&harness, Role::Toolbar, "Formatting", "Bold");

    select(&mut harness, 0, 4);
    assert_bounds_hold(&harness, Role::Toolbar, "Selection formatting", "Bold");

    press(&mut harness, Modifiers::COMMAND, Key::F);
    assert_bounds_hold(&harness, Role::Search, "Find and replace", "Find in note");
}

#[test]
fn every_toolbar_button_is_one_height_on_one_line_whatever_its_glyph() {
    let harness = harness("Some text\n");
    let toolbar = harness.get_by_role_and_label(Role::Toolbar, "Formatting");
    let combo_rect = toolbar.get_by_label("Paragraph style").rect();
    assert_eq!(combo_rect.height(), 28.0, "Paragraph style");
    let buttons: Vec<_> = toolbar
        .query_all_by_role(Role::Button)
        .map(|button| {
            (
                button.accesskit_node().label().unwrap_or_default(),
                button.rect(),
            )
        })
        .collect();
    assert!(buttons.len() >= 13, "{buttons:?}");
    for (name, rect) in &buttons {
        assert_eq!(rect.height(), 28.0, "{name}");
        assert_eq!(rect.top(), buttons[0].1.top(), "{name}");
        assert_eq!(rect.top(), combo_rect.top(), "{name}");
        // The inline formats are wider, matching the toolbar proportions.
        let width = if ["Bold", "Italic", "Underline", "Strikethrough"]
            .iter()
            .any(|format| name == *format)
        {
            36.0
        } else {
            28.0
        };
        assert_eq!(rect.width(), width, "{name}");
    }
}

#[test]
fn editor_theme_overrides_follow_live_appearance_without_clobbering_visuals() {
    let ctx = egui::Context::default();
    let sentinel_radius = egui::CornerRadius::same(11);
    ctx.all_styles_mut(|style| {
        style.visuals.widgets.inactive.corner_radius = sentinel_radius;
    });
    let light = editor_egui::EditorTheme {
        brand: egui::Color32::from_rgb(0x11, 0x22, 0x33),
        ..editor_egui::EditorTheme::light()
    };
    let dark = editor_egui::EditorTheme {
        brand: egui::Color32::from_rgb(0x44, 0x55, 0x66),
        ..editor_egui::EditorTheme::dark()
    };
    editor_egui::set_theme(&ctx, light);
    editor_egui::set_theme(&ctx, dark);

    // Calling set_theme must leave egui's global visuals untouched.
    assert_eq!(
        ctx.global_style().visuals.widgets.inactive.corner_radius,
        sentinel_radius
    );

    use editor_egui::palette::ThemeExt as _;
    ctx.set_theme(egui::Theme::Light);
    assert_eq!(ctx.get_lb_theme().accent(), light.brand);
    assert_eq!(ctx.get_lb_theme().neutral_bg(), light.background);
    ctx.set_theme(egui::Theme::Dark);
    assert_eq!(ctx.get_lb_theme().accent(), dark.brand);
    assert_eq!(ctx.get_lb_theme().neutral_bg(), dark.background);
    assert_eq!(ctx.get_lb_theme().muted(), dark.muted);
}

#[test]
fn selection_highlight_paints_above_fenced_and_indented_code_block_backgrounds() {
    use editor_egui::palette::ThemeExt as _;
    use egui::Shape;

    fn flatten_rects(shape: &Shape, out: &mut Vec<egui::Color32>) {
        match shape {
            Shape::Rect(rect) => out.push(rect.fill),
            Shape::Vec(shapes) => {
                for inner in shapes {
                    flatten_rects(inner, out);
                }
            }
            _ => {}
        }
    }

    for (label, markdown, select_needle) in [
        (
            "fenced",
            "Intro paragraph.\n\n```sh\necho hello world\n```\n",
            "hello world",
        ),
        (
            "indented",
            "Intro paragraph.\n\n    echo indented world\n",
            "indented world",
        ),
    ] {
        let ctx = egui::Context::default();
        editor_egui::register_font_system(&ctx, editor_egui::fonts::default_font_database());
        ctx.set_theme(egui::Theme::Dark);
        let theme = ctx.get_lb_theme();
        let mut editor = Editor::new(&ctx, markdown, MdConfig::default());
        let start = markdown.find(select_needle).expect("needle in markdown");
        let end = start + select_needle.len();
        editor.edit.renderer.buffer.current.selection = (Grapheme(start), Grapheme(end));
        let mut output = egui::FullOutput::default();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640.0, 480.0),
                )),
                ..Default::default()
            };
            output = ctx.run_ui(input, |ui| {
                editor.show(ui);
            });
            output.textures_delta.clear();
        }
        let mut fills = Vec::new();
        for clipped in &output.shapes {
            flatten_rects(&clipped.shape, &mut fills);
        }
        let bg_idx = fills
            .iter()
            .position(|fill| *fill == theme.muted())
            .unwrap_or_else(|| panic!("{label}: expected opaque code block bg fill in {fills:?}"));
        let sel_idx = fills
            .iter()
            .position(|fill| *fill == theme.selection_bg())
            .unwrap_or_else(|| panic!("{label}: expected selection_bg fill in {fills:?}"));
        assert!(
            bg_idx < sel_idx,
            "{label}: code block background ({bg_idx}) must paint before selection highlight ({sel_idx})"
        );
    }
}
