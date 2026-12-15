//! Selecting text in a PDF tab through the pointer, the keyboard and
//! AccessKit: a drag over the pages selects text, which shows under a
//! mark that reads it, and Mod-C, the Edit menu's Copy and the context
//! menu's Copy hand it to the clipboard.

use crate::support;
use std::path::Path;

use app_core::{Platform, TabId};
use egui::{CursorIcon, Event, Key, Modifiers, PointerButton, Pos2, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use support::{FakePicker, FakeSystem, create_workspace, harness_with, settle, step_until};

type Ui = Harness<'static, app_ui::NouraUi>;

fn pdf(name: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../app-core/tests/fixtures/pdf")
            .join(name),
    )
    .unwrap()
}

/// Mod on `platform`: ⌘ on macOS, Ctrl elsewhere.
fn command_on(platform: Platform) -> Modifiers {
    match platform {
        Platform::MacOs => Modifiers::MAC_CMD | Modifiers::COMMAND,
        Platform::Windows | Platform::Linux | Platform::Ios | Platform::Android => {
            Modifiers::CTRL | Modifiers::COMMAND
        }
    }
}

fn active(harness: &Ui) -> TabId {
    harness.state().app().active_tab().unwrap().id()
}

/// The point `[x, y]` of the first page of text.pdf, in its own points
/// from its top-left corner, on the screen.
fn on_page(harness: &Ui, [x, y]: [f32; 2]) -> Pos2 {
    let page = harness
        .get_by_role_and_label(Role::Image, "Page 1 of 3")
        .rect();
    let scale = page.width() / 612.0;
    page.min + egui::vec2(x, y) * scale
}

fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Press at `from`, drag to `to` over a few frames, and let go.
fn drag(harness: &mut Ui, from: Pos2, to: Pos2) {
    harness.input_mut().events.extend([
        Event::PointerMoved(from),
        button(from, PointerButton::Primary, true),
    ]);
    harness.step();
    for step in 1..=4 {
        let at = from.lerp(to, step as f32 / 4.0);
        harness.input_mut().events.push(Event::PointerMoved(at));
        harness.step();
    }
    harness
        .input_mut()
        .events
        .push(button(to, PointerButton::Primary, false));
    harness.step();
}

/// The text the clipboard took, oldest first.
fn copies(system: &FakeSystem) -> Vec<String> {
    system
        .calls()
        .into_iter()
        .filter_map(|call| call.strip_prefix("copy ").map(str::to_owned))
        .collect()
}

/// What the marks over the selected text read, page by page.
fn selection(harness: &Ui) -> Vec<String> {
    harness
        .query_all_by_role_and_label(Role::Mark, "Selection")
        .filter_map(|mark| mark.value())
        .collect()
}

// In text.pdf, 24-point Helvetica lines start 72 points in, on baselines
// 92 and 122 points down. "page." starts 125.3 points in on the first,
// and "An" ends 101.4 points in on the second.

#[test]
fn a_drag_selects_text_that_mod_c_and_both_copy_items_copy() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("text.pdf"), pdf("text.pdf")).unwrap();
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_with(app_data.path(), FakePicker::default(), system.clone());
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "text.pdf")
        .click();
    harness.run_steps(4);
    step_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Image, "Page 1 of 3")
            .is_some()
    });

    // The pointer turns to an I-beam over the text once it's read.
    let text = on_page(&harness, [80.0, 115.0]);
    step_until(&mut harness, |harness| {
        harness.hover_at(text);
        harness.output().platform_output.cursor_icon == CursorIcon::Text
    });
    harness.hover_at(on_page(&harness, [400.0, 500.0]));
    harness.step();
    assert_eq!(
        harness.output().platform_output.cursor_icon,
        CursorIcon::Default
    );

    // From before "page." to after "An", across the line break.
    let from = on_page(&harness, [127.0, 85.0]);
    let to = on_page(&harness, [100.0, 115.0]);
    let page = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Image, "Page 1 of 3")
            .rect()
    };
    let before = page(&harness);
    drag(&mut harness, from, to);
    harness.run_steps(2);
    assert_eq!(selection(&harness), ["page.\nAn"]);
    // The drag selected without moving the pages.
    assert_eq!(page(&harness), before);
    // The mark covers both lines, from "An" on the second to the end of
    // "page." on the first.
    let mark = harness
        .get_by_role_and_label(Role::Mark, "Selection")
        .rect();
    assert!(mark.contains(on_page(&harness, [130.0, 80.0])), "{mark:?}");
    assert!(mark.contains(on_page(&harness, [80.0, 120.0])), "{mark:?}");
    assert!(!mark.contains(on_page(&harness, [80.0, 60.0])), "{mark:?}");
    assert!(copies(&system).is_empty(), "selecting copies nothing");

    let command = command_on(Platform::current());
    harness.key_press_modifiers(command, Key::C);
    harness.run_steps(2);
    assert_eq!(copies(&system), ["page.\nAn"]);

    // The Edit menu's Copy sends the event the shortcut makes.
    harness.event(Event::Copy);
    harness.run_steps(2);
    assert_eq!(copies(&system).len(), 2);

    // A right-click offers Copy.
    let inside = on_page(&harness, [130.0, 85.0]);
    harness.input_mut().events.extend([
        Event::PointerMoved(inside),
        button(inside, PointerButton::Secondary, true),
        button(inside, PointerButton::Secondary, false),
    ]);
    harness.run_steps(2);
    harness.get_by_role_and_label(Role::Button, "Copy").click();
    harness.run_steps(2);
    assert_eq!(copies(&system), ["page.\nAn"; 3]);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Copy")
            .is_none()
    );

    // Escape selects nothing, and then Mod-C leaves the clipboard alone.
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    assert!(selection(&harness).is_empty());
    assert!(
        !harness
            .state()
            .app()
            .pdf(active(&harness))
            .unwrap()
            .has_selection()
    );
    harness.key_press_modifiers(command, Key::C);
    harness.run_steps(2);
    assert_eq!(copies(&system).len(), 3);
    // Without text selected, a right-click offers nothing.
    harness.input_mut().events.extend([
        button(inside, PointerButton::Secondary, true),
        button(inside, PointerButton::Secondary, false),
    ]);
    harness.run_steps(2);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Copy")
            .is_none()
    );

    // Mod-A selects every page's text, and Mod-C copies it once read.
    harness.key_press_modifiers(command, Key::A);
    step_until(&mut harness, |harness| {
        selection(harness).first().map(String::as_str) == Some("First page.\nAn apple a day.")
    });
    harness.key_press_modifiers(command, Key::C);
    step_until(&mut harness, |_| copies(&system).len() == 4);
    assert_eq!(
        copies(&system)[3],
        "First page.\nAn apple a day.\nSecond page.\nNo fruit here.\n\
         Third page.\nApple and apple again."
    );

    // A click without a drag selects nothing.
    harness.input_mut().events.extend([
        Event::PointerMoved(text),
        button(text, PointerButton::Primary, true),
        button(text, PointerButton::Primary, false),
    ]);
    harness.run_steps(2);
    assert!(selection(&harness).is_empty());
}

#[test]
fn a_drag_held_near_the_bottom_of_the_view_scrolls_and_selects_on() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("text.pdf"), pdf("text.pdf")).unwrap();
    let mut harness = harness_with(
        app_data.path(),
        FakePicker::default(),
        FakeSystem::new(Platform::current()),
    );
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::TreeItem, "text.pdf")
        .click();
    harness.run_steps(4);
    step_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Image, "Page 1 of 3")
            .is_some()
    });
    let text = on_page(&harness, [80.0, 115.0]);
    step_until(&mut harness, |harness| {
        harness.hover_at(text);
        harness.output().platform_output.cursor_icon == CursorIcon::Text
    });

    let view = harness
        .get_by_role_and_label(Role::ScrollView, "Pages")
        .rect();
    let top = harness
        .get_by_role_and_label(Role::Image, "Page 1 of 3")
        .rect()
        .top();
    let from = on_page(&harness, [60.0, 85.0]);
    let edge = egui::pos2(view.center().x, view.bottom() - 4.0);
    harness.input_mut().events.extend([
        Event::PointerMoved(from),
        button(from, PointerButton::Primary, true),
    ]);
    harness.step();
    for _ in 0..30 {
        harness.input_mut().events.push(Event::PointerMoved(edge));
        harness.step();
    }
    harness
        .input_mut()
        .events
        .push(button(edge, PointerButton::Primary, false));
    harness.run_steps(2);

    let moved = harness
        .query_by_role_and_label(Role::Image, "Page 1 of 3")
        .map_or(f32::NEG_INFINITY, |page| page.rect().top());
    assert!(
        moved < top - 100.0,
        "the pages stayed put: {top} to {moved}"
    );
    let selected = harness
        .state()
        .app()
        .pdf(active(&harness))
        .unwrap()
        .selected_text()
        .unwrap_or_default();
    assert!(
        selected.starts_with("First page.\nAn apple a day.\nSecond page."),
        "{selected:?}"
    );
}
