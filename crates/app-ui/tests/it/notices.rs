//! The notice at the bottom of the window through AccessKit: one that says an
//! action worked goes by itself, but not while you point at it or use its
//! buttons, and a problem stays until you dismiss it. Screen readers speak
//! both. A notice covers no control, and brings back a file you moved to
//! the trash.

use crate::support;
use std::sync::atomic::Ordering;

use app_core::{OpenAs, Platform};
use app_ui::NouraUi;
use egui::{
    Key, Modifiers,
    accesskit::{Live, Role},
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

/// Where the notice that shows is.
fn bar(harness: &Harness<'static, NouraUi>) -> egui::Rect {
    harness
        .get_all_by_role(Role::Status)
        .find(|node| {
            node.query_by_role_and_label(Role::Button, "Dismiss")
                .is_some()
        })
        .expect("a notice shows")
        .rect()
}

#[test]
fn a_notice_covers_no_part_of_a_page() {
    let stage = Stage::workspace("Garden");
    stage.write("Plan.md", "Plan.\n");
    if stage.install(&[support::plugins::CHAT], true).is_none() {
        return;
    }
    support::set_up_provider(stage.app_data());
    let Scene {
        mut harness,
        system,
        ..
    } = stage.draw(Draw::Test);
    system.trash_works.store(true, Ordering::SeqCst);
    support::kit::open_page(&mut harness, "Chat");
    let send = |harness: &Harness<'static, NouraUi>| {
        harness.get_by_role_and_label(Role::Button, "Send").rect()
    };
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Send")
            .is_some()
    });
    let before = send(&harness);

    trash_plan(&mut harness);
    let notice = bar(&harness);
    assert!(send(&harness).bottom() <= notice.top());
    let title = harness.get_by_label(TRASHED).rect().center().y;
    let dismiss = harness.get_by_role_and_label(Role::Button, "Dismiss");
    assert!((title - dismiss.rect().center().y).abs() <= 1.5);
    let search = harness.get_by_role_and_label(Role::Button, "Search").rect();
    assert!(notice.left() >= search.right(), "the sidebar stays clear");

    // The restart an update waits for goes above it, over nothing either.
    crate::updates::offer_restart(harness.state_mut().app_mut(), "0.9.0");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Restart")
            .is_some()
    });
    settle(&mut harness);
    let restart = harness
        .get_by_role_and_label(Role::Button, "Restart")
        .rect();
    assert!(restart.bottom() <= bar(&harness).top());
    assert!(send(&harness).bottom() <= restart.top());

    // Without them, the page has its place back.
    harness.get_by_role_and_label(Role::Button, "Later").click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Dismiss")
        .click();
    settle(&mut harness);
    assert_eq!(send(&harness), before);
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
