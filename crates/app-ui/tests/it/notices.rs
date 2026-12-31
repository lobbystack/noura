//! The notice in the window's corner through AccessKit: one that says an
//! action worked goes by itself, but not while you point at it or use its
//! buttons, and a problem stays until you dismiss it. Screen readers speak
//! both. A notice takes no room in the page, stays in the standard corner on
//! Chat and Orbs, covers no small field you write in elsewhere and no dialog,
//! and brings back a file you moved to the trash.

use crate::support;
use std::sync::atomic::Ordering;

use app_core::{LanguageChoice, OpenAs, Platform};
use app_ui::NouraUi;
use egui::{
    Key, Modifiers,
    accesskit::{Live, NodeId, Role},
};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{
    press_with,
    scenes::{Draw, Scene, Stage},
    settle, wait_until,
};

const TRASHED: &str = "Moved \u{201c}Plan\u{201d} to the trash";
const WORKSPACE_TRASHED: &str = "Moved \u{201c}Plan\u{201d} to .noura/trash";
const BROKEN: &str = "Couldn't open the link";

/// A window on a workspace of two notes, one with a link that leads
/// nowhere.
fn window() -> (Harness<'static, NouraUi>, [tempfile::TempDir; 2]) {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    support::create_workspace(app_data.path(), &folder);
    std::fs::write(folder.join("Plan.md"), "Plan.\n").unwrap();
    std::fs::write(folder.join("Read.md"), "See [[Missing]].\n").unwrap();
    let system = support::FakeSystem::new(Platform::Linux);
    system.trash_works.store(true, Ordering::SeqCst);
    let mut harness = support::harness_on(
        app_data.path(),
        support::FakePicker::default(),
        system,
        |_| {},
    );
    settle(&mut harness);
    (harness, [app_data, parent])
}

fn trash_plan(harness: &mut Harness<'static, NouraUi>) {
    harness.state_mut().app_mut().trash("Plan.md");
    settle(harness);
    harness.get_by_label(TRASHED);
}

/// Move `Plan.md` into the workspace trash so the notice stays until dismissed
/// and does not expire during plugin redraws on slow CI runners.
fn trash_plan_staying(harness: &mut Harness<'static, NouraUi>) {
    harness.state_mut().app_mut().trash("Plan.md");
    settle(harness);
    harness.get_by_label(WORKSPACE_TRASHED);
}

/// Draw the window as it stands `seconds` later.
fn wait(harness: &mut Harness<'static, NouraUi>, seconds: f64) {
    let now = harness.ctx.input(|input| input.time);
    harness.input_mut().time = Some(now + seconds);
    harness.step();
    harness.input_mut().time = None;
    harness.step();
}

#[test]
fn a_finished_action_goes_by_itself_and_a_screen_reader_hears_it() {
    let (mut harness, _folders) = window();
    trash_plan(&mut harness);
    let title = harness.get_by_label(TRASHED);
    assert_eq!(title.accesskit_node().live(), Live::Polite);

    wait(&mut harness, 3.0);
    harness.get_by_label(TRASHED);
    wait(&mut harness, 10.0);
    assert!(harness.query_by_label(TRASHED).is_none());
}

#[test]
fn a_notice_waits_while_you_point_at_it_or_use_its_buttons() {
    let (mut harness, _folders) = window();
    trash_plan(&mut harness);
    let over = harness.get_by_label(TRASHED).rect().center();
    harness.event(egui::Event::PointerMoved(over));
    harness.step();
    wait(&mut harness, 60.0);
    harness.get_by_label(TRASHED);

    harness
        .get_by_role_and_label(Role::Button, "Dismiss")
        .focus();
    harness.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
    harness.step();
    harness.step();
    wait(&mut harness, 60.0);
    harness.get_by_label(TRASHED);

    harness.ctx.memory_mut(|memory| {
        if let Some(id) = memory.focused() {
            memory.surrender_focus(id);
        }
    });
    harness.step();
    wait(&mut harness, 13.0);
    assert!(harness.query_by_label(TRASHED).is_none());
}

#[test]
fn a_problem_stays_until_you_dismiss_it() {
    let (mut harness, _folders) = window();
    let app = harness.state_mut().app_mut();
    app.open_file("Read.md", OpenAs::Kept);
    settle(&mut harness);
    let app = harness.state_mut().app_mut();
    let tab = app.active_tab().expect("the note opened").id();
    app.follow_note_link(tab, "Missing", OpenAs::Preview);
    settle(&mut harness);
    let title = harness.get_by_label(BROKEN);
    assert_eq!(title.accesskit_node().live(), Live::Assertive);

    wait(&mut harness, 3600.0);
    harness.get_by_label(BROKEN);
    harness
        .get_by_role_and_label(Role::Button, "Dismiss")
        .click();
    harness.step();
    harness.step();
    assert!(harness.query_by_label(BROKEN).is_none());
}

/// The card with the button `button`.
fn card<'a>(harness: &'a Harness<'static, NouraUi>, button: &str) -> egui_kittest::Node<'a> {
    [Role::Status, Role::Alert]
        .into_iter()
        .flat_map(|role| harness.query_all_by_role(role))
        .find(|node| node.query_by_role_and_label(Role::Button, button).is_some())
        .expect("a card shows")
}

fn button(harness: &Harness<'static, NouraUi>, name: &str) -> egui::Rect {
    harness.get_by_role_and_label(Role::Button, name).rect()
}

fn overlap(a: egui::Rect, b: egui::Rect) -> bool {
    a.intersect(b).is_positive()
}

#[test]
fn a_card_stays_in_the_corner_on_chat_and_orbs_and_moves_nothing() {
    let stage = Stage::workspace("Garden");
    stage.write("Plan.md", "Plan.\n");
    let shipped = [support::plugins::CHAT, support::plugins::ORBS];
    if stage.install(&shipped, true).is_none() {
        return;
    }
    support::set_up_provider(stage.app_data());
    let Scene {
        mut harness,
        folder,
        ..
    } = stage.draw(Draw::Test);
    for (page, field) in [("Chat", "Ask anything"), ("Orbs", "Message Noura")] {
        harness.set_size(egui::vec2(1100.0, 800.0));
        settle(&mut harness);
        if page == "Orbs" {
            harness.state_mut().app_mut().create_orb("Noura").unwrap();
            support::kit::open_orb(&mut harness, "Noura");
        } else {
            support::kit::open_page(&mut harness, page);
        }
        wait_until(&mut harness, |harness| {
            harness.query_by_role_and_label(Role::Form, field).is_some()
        });
        for size in [egui::vec2(1100.0, 800.0), egui::vec2(640.0, 420.0)] {
            harness.set_size(size);
            settle(&mut harness);
            if page == "Orbs" && harness.query_by_role_and_label(Role::Form, field).is_none() {
                harness
                    .get_by_role_and_label(Role::Complementary, "Noura")
                    .get_by_role_and_label(Role::Button, "Close")
                    .click();
                wait_until(&mut harness, |harness| {
                    harness.query_by_role_and_label(Role::Form, field).is_some()
                });
            }
            let box_of = |harness: &Harness<'static, NouraUi>| {
                harness.get_by_role_and_label(Role::Form, field).rect()
            };
            let (before, send) = (box_of(&harness), button(&harness, "Send"));
            let corner = harness.ctx.content_rect().right_bottom() - egui::vec2(24.0, 24.0);
            crate::updates::offer_restart(harness.state_mut().app_mut(), "0.9.0");
            wait_until(&mut harness, |harness| {
                harness.state().app().updates().offers_restart()
            });
            trash_plan_staying(&mut harness);
            assert_eq!(box_of(&harness), before, "{page} at {size}");
            assert_eq!(button(&harness, "Send"), send, "{page} at {size}");
            let notice = card(&harness, "Dismiss").rect();
            let offer = card(&harness, "Restart").rect();
            assert!(
                (notice.max - corner).length() <= 1.0,
                "{page} at {size}: notice {notice} expected corner {corner}"
            );
            assert!(
                (offer.right() - corner.x).abs() <= 1.0,
                "{page} at {size}: offer {offer} expected right {}",
                corner.x
            );
            assert!(offer.bottom() < notice.top());

            // Focusing and typing in the message box keeps cards in the corner.
            harness
                .get_by_role_and_label(Role::MultilineTextInput, field)
                .focus();
            settle(&mut harness);
            harness.event(egui::Event::Paste("One line.\n".repeat(4)));
            settle(&mut harness);
            assert!(box_of(&harness).height() > before.height() + 20.0);
            let notice = card(&harness, "Dismiss").rect();
            assert!(
                (notice.max - corner).length() <= 1.0,
                "{page} at {size} while typing: notice {notice} expected corner {corner}"
            );
            press_with(&mut harness, Modifiers::COMMAND, Key::A);
            support::press(&mut harness, Key::Backspace);
            harness.state_mut().app_mut().hide_update_offer();
            harness.state_mut().app_mut().dismiss_notice();
            settle(&mut harness);
            assert_eq!(box_of(&harness), before, "{page} at {size}");
            std::fs::write(folder.join("Plan.md"), "Plan.\n").unwrap();
        }
    }
}

#[test]
fn a_card_covers_no_field_you_write_in_and_still_takes_a_click() {
    let stage = Stage::workspace("Garden");
    stage.write("Plan.md", "Plan.\n");
    let vet = support::files::task("b", "status: todo\n", "Notes.\n");
    stage.write("tasks/Call the vet.md", &vet);
    if stage.install(&[support::plugins::TASKS], true).is_none() {
        return;
    }
    let Scene { mut harness, .. } = stage.draw(Draw::Test);
    harness.set_size(egui::vec2(640.0, 420.0));
    support::kit::open_page(&mut harness, "Tasks");
    harness
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(&mut harness, |harness| {
        let task = harness.query_by_role_and_label(Role::ListBoxOption, "Call the vet");
        task.is_some()
    });
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Call the vet")
        .click();
    let add = |harness: &Harness<'static, NouraUi>| {
        let field = harness.query_by_role_and_label(Role::TextInput, "Add subtask");
        field.map(|field| field.rect())
    };
    wait_until(&mut harness, |harness| add(harness).is_some());
    trash_plan_staying(&mut harness);
    let corner = card(&harness, "Dismiss").rect();
    assert!(overlap(corner, add(&harness).unwrap()), "the test's point");
    harness
        .get_by_role_and_label(Role::TextInput, "Add subtask")
        .focus();
    settle(&mut harness);
    let above = card(&harness, "Dismiss").rect();
    let field = add(&harness).unwrap();
    assert!(!overlap(above, field), "{above} {field}");

    // The field loses the keyboard as you press, and the card stays put.
    let at = button(&harness, "Dismiss").center();
    harness.hover_at(at);
    settle(&mut harness);
    harness.drag_at(at);
    harness.run_steps(3);
    assert_eq!(card(&harness, "Dismiss").rect(), above);
    harness.drop_at(at);
    settle(&mut harness);
    assert!(harness.query_by_label(WORKSPACE_TRASHED).is_none());
}

#[test]
fn a_page_keeps_its_height_as_a_notice_comes_and_goes() {
    let (mut harness, _folders) = window();
    let app = harness.state_mut().app_mut();
    app.open_file("Read.md", OpenAs::Kept);
    settle(&mut harness);
    let text = |harness: &Harness<'static, NouraUi>| {
        let document = harness.get_by_role_and_label(Role::Document, "Note text");
        document.rect()
    };
    let before = text(&harness);
    trash_plan(&mut harness);
    assert_eq!(text(&harness), before);
    let notice = card(&harness, "Dismiss").rect();
    let window = harness.ctx.content_rect();
    let corner = window.right_bottom() - egui::vec2(24.0, 24.0);
    assert!((notice.max - corner).length() <= 1.0, "{notice} {window}");
    harness.state_mut().app_mut().dismiss_notice();
    settle(&mut harness);
    assert_eq!(text(&harness), before);
}

/// Check that the card with the button `first` lines up: its words share a
/// left edge, its buttons share their middle with the words, and the room
/// around both is the same on every side. Returns how many buttons it has
/// and how many lines of words.
fn lines_up(harness: &Harness<'static, NouraUi>, first: &str) -> (usize, usize) {
    let node = card(harness, first);
    let card = node.rect();
    let words: Vec<_> = node.query_all_by_role(Role::Label).collect();
    let words: Vec<_> = words.iter().map(|node| node.rect()).collect();
    let buttons: Vec<_> = node
        .query_all_by_role(Role::Button)
        .map(|button| button.rect())
        .collect();
    let same = |a: f32, b: f32, what: &str| {
        assert!((a - b).abs() <= 0.5, "{first}: {what}: {a} {b} in {card}");
    };
    same(card.width(), 356.0, "the width");
    let left = words[0].left();
    for text in &words {
        same(text.left(), left, "the words' left edge");
    }
    let text = words.iter().copied().reduce(|a, b| a | b).unwrap();
    let row = buttons.iter().copied().reduce(|a, b| a | b).unwrap();
    for button in &buttons {
        same(button.center().y, text.center().y, "the middle");
        same(button.height(), 24.0, "a button's height");
    }
    assert!(text.right() <= row.left(), "{first}: {text} {row}");
    let all = text | row;
    let edge = 17.0; // the border and the padding
    same(all.left() - card.left(), edge, "the left padding");
    same(card.right() - all.right(), edge, "the right padding");
    same(all.top() - card.top(), edge, "the top padding");
    same(card.bottom() - all.bottom(), edge, "the bottom padding");
    (buttons.len(), words.len())
}

#[test]
fn a_card_s_words_and_buttons_line_up_in_every_language() {
    let long = "The plan for the vegetable garden behind the house this spring";
    for (language, dismiss, restart) in [
        (LanguageChoice::En, "Dismiss", "Restart"),
        (LanguageChoice::Fr, "Ignorer", "Redémarrer"),
        (LanguageChoice::Es, "Descartar", "Reiniciar"),
    ] {
        let (mut harness, folders) = window();
        let folder = folders[1].path().join("Garden");
        std::fs::write(folder.join(format!("{long}.md")), "Beds.\n").unwrap();
        std::fs::create_dir(folder.join("Old")).unwrap();
        harness.state_mut().app_mut().set_language(language);
        settle(&mut harness);

        // A title and two buttons, then a title that wraps.
        harness.state_mut().app_mut().trash("Plan.md");
        settle(&mut harness);
        assert_eq!(lines_up(&harness, dismiss), (2, 1));
        let first = card(&harness, dismiss).rect();
        harness.state_mut().app_mut().trash(&format!("{long}.md"));
        settle(&mut harness);
        assert_eq!(lines_up(&harness, dismiss), (2, 1));
        assert!(card(&harness, dismiss).rect().height() > first.height());

        // One button.
        harness.state_mut().app_mut().trash("Old");
        settle(&mut harness);
        assert_eq!(lines_up(&harness, dismiss), (1, 1));

        // A title and a message, with two buttons and with one.
        let app = harness.state_mut().app_mut();
        app.open_file("Read.md", OpenAs::Kept);
        settle(&mut harness);
        let tab = harness.state().app().active_tab().unwrap().id();
        for (link, buttons) in [("Missing", 2), ("../../Missing", 1)] {
            let app = harness.state_mut().app_mut();
            app.follow_note_link(tab, link, OpenAs::Preview);
            settle(&mut harness);
            assert_eq!(lines_up(&harness, dismiss), (buttons, 2), "{link}");
        }

        crate::updates::offer_restart(harness.state_mut().app_mut(), "0.9.0");
        wait_until(&mut harness, |harness| {
            harness.state().app().updates().offers_restart()
        });
        settle(&mut harness);
        assert_eq!(lines_up(&harness, restart), (2, 1));
    }
}

#[test]
fn undo_in_the_notice_or_from_the_keyboard_brings_a_trashed_file_back() {
    let (mut harness, folders) = window();
    let plan = folders[1].path().join("Garden/Plan.md");
    trash_plan(&mut harness);
    assert!(!plan.exists());
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    settle(&mut harness);
    assert_eq!(std::fs::read_to_string(&plan).unwrap(), "Plan.\n");
    assert!(harness.query_by_label(TRASHED).is_none());

    // The notice can be gone by the time you change your mind.
    trash_plan(&mut harness);
    harness.state_mut().app_mut().dismiss_notice();
    settle(&mut harness);
    press_with(&mut harness, Modifiers::COMMAND, Key::Z);
    settle(&mut harness);
    assert_eq!(std::fs::read_to_string(&plan).unwrap(), "Plan.\n");
}

/// The control that has the keyboard, by its ID, and its role and name.
fn focused(harness: &Harness<'static, NouraUi>) -> Option<(NodeId, String)> {
    let mut nodes = harness.query_all(egui_kittest::kittest::By::new());
    let node = nodes.find(|node| node.is_focused())?;
    let node = node.accesskit_node();
    let name = format!("{:?} {:?}", node.role(), node.label());
    (!node.is_root()).then(|| (node.locate().0, name))
}

/// The keyboard stays on every control it stops at while a notice comes and
/// goes. `folder` is the workspace's.
fn keeps_the_keyboard(harness: &mut Harness<'static, NouraUi>, folder: &std::path::Path) {
    let mut stops = Vec::new();
    for _ in 0..80 {
        support::press(harness, Key::Tab);
        let Some(stop) = focused(harness) else {
            continue;
        };
        if stops.contains(&stop) {
            break;
        }
        std::fs::write(folder.join("Loose.md"), "Loose.\n").unwrap();
        harness.state_mut().app_mut().trash("Loose.md");
        settle(harness);
        assert!(harness.state().app().notice().is_some());
        assert_eq!(focused(harness).as_ref(), Some(&stop), "it shows");
        harness.state_mut().app_mut().dismiss_notice();
        settle(harness);
        assert_eq!(focused(harness).as_ref(), Some(&stop), "it went");
        stops.push(stop);
    }
    assert!(stops.len() > 3, "{stops:?}");
}

#[test]
fn the_keyboard_stays_where_it_is_as_a_notice_comes_and_goes() {
    let (mut harness, folders) = window();
    let folder = folders[1].path().join("Garden");
    keeps_the_keyboard(&mut harness, &folder);
    let app = harness.state_mut().app_mut();
    app.open_file("Read.md", OpenAs::Kept);
    settle(&mut harness);
    keeps_the_keyboard(&mut harness, &folder);
}

#[test]
fn the_keyboard_and_a_menu_stay_on_a_plugin_s_page_as_a_notice_comes_and_goes() {
    let Some(mut scene) = support::scenes::build("tasks-page") else {
        return;
    };
    let (harness, folder) = (&mut scene.harness, scene.folder.clone());
    keeps_the_keyboard(harness, &folder);

    std::fs::write(folder.join("Loose.md"), "Loose.\n").unwrap();
    harness.state_mut().app_mut().trash("Loose.md");
    settle(harness);
    let menu = |harness: &Harness<'static, NouraUi>| {
        let item = harness.query_by_role_and_label(Role::MenuItemRadio, "In progress");
        item.is_some()
    };
    for (role, name) in [
        (Role::ListBoxOption, "All"),
        (Role::ListBoxOption, "Read the manual"),
        (Role::Button, "Status"),
    ] {
        harness.get_by_role_and_label(role, name).click();
        settle(harness);
    }
    assert!(menu(harness));
    harness.state_mut().app_mut().dismiss_notice();
    settle(harness);
    assert!(menu(harness));
}

#[test]
fn a_notice_covers_no_part_of_a_dialog_and_works_beside_it() {
    let (mut harness, folders) = window();
    let folder = folders[1].path().join("Garden");
    let sizes = [egui::vec2(1100.0, 800.0), egui::vec2(640.0, 420.0)];
    for (size, notice_first) in sizes
        .into_iter()
        .flat_map(|size| [(size, false), (size, true)])
    {
        harness.set_size(size);
        for name in ["Settings", "Move \u{201c}Old\u{201d} to the trash?"] {
            std::fs::write(folder.join("Plan.md"), "Plan.\n").unwrap();
            std::fs::create_dir_all(folder.join("Old")).unwrap();
            std::fs::write(folder.join("Old/Menu.md"), "Soup.\n").unwrap();
            let open = |harness: &mut Harness<'static, NouraUi>| {
                let app = harness.state_mut().app_mut();
                match name {
                    "Settings" => app.open_settings_at("ai"),
                    _ => app.request_trash("Old"),
                }
                settle(harness);
            };
            if notice_first {
                trash_plan(&mut harness);
                open(&mut harness);
            } else {
                open(&mut harness);
                trash_plan(&mut harness);
            }
            let notice = card(&harness, "Dismiss").rect();
            if name == "Settings" {
                let dialog = harness.get_by_role_and_label(Role::Dialog, name).rect();
                assert!(!overlap(dialog, notice), "{size}: {dialog} {notice}");
                assert!(dialog.top() >= 0.0);
            } else {
                for name in ["Cancel", "Move to Trash"] {
                    let button = button(&harness, name);
                    assert!(!overlap(button, notice), "{size}: {button} {notice}");
                }
            }
            // It takes a click, and the dialog stays.
            harness
                .get_by_role_and_label(Role::Button, "Dismiss")
                .click();
            settle(&mut harness);
            assert!(harness.query_by_label(TRASHED).is_none(), "{size} {name}");
            let app = harness.state_mut().app_mut();
            if name == "Settings" {
                assert!(app.settings().is_some());
                app.close_settings();
            } else {
                assert!(app.pending_trash().is_some());
                app.cancel_trash();
            }
            settle(&mut harness);
        }
    }
}
