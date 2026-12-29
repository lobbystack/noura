//! A window reads what the running plugins show from one frame, the
//! Inbox's plugin sections included. A frame stays as it is while the
//! plugins draw again on their threads, and the next frame shows what they
//! drew. Asking a plugin for a change goes
//! through one entry point, and a change that fails says why in one
//! notice.

use crate::support;
use app_core::PluginAction;
use support::{
    Fixture,
    tasks::{self, PAGE, with_tasks},
};

#[test]
fn a_window_reads_a_plugin_s_rail_page_view_and_sidebar_from_one_frame() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };

    let frame = app.plugin_frame();
    assert!(
        frame
            .pages()
            .iter()
            .any(|(id, title)| id == PAGE && title == "Tasks"),
        "the frame lists the Tasks page: {:?}",
        frame.pages()
    );
    assert!(matches!(frame.page(PAGE), Some(Ok(_))));
    assert!(matches!(frame.sidebar(PAGE), Some(Ok(_))));
}

#[test]
fn the_inbox_shares_its_plugin_sections_with_the_frame_a_window_draws_with() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    support::plugins::wait_until(&mut app, "the Inbox shows a Tasks section", |app| {
        let frame = app.plugin_frame();
        app.inbox(&frame)
            .sections
            .iter()
            .any(|section| section.plugin_id == "tasks")
    });

    let frame = app.plugin_frame();
    let inbox = app.inbox(&frame);
    for section in inbox
        .sections
        .iter()
        .filter(|section| section.plugin_id == "tasks")
    {
        let drawn = frame
            .inbox_section("tasks", &section.section_id)
            .expect("the frame holds the section");
        // The Inbox holds the frame's view, not a copy of it.
        assert!(std::ptr::eq(section.content.as_ref(), drawn));
    }
}

#[test]
fn the_frame_a_window_holds_stays_while_the_plugin_draws_again_and_the_next_shows_it() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let held = app.plugin_frame();
    let before = held.page(PAGE).cloned();

    tasks::show_filters(&mut app);
    support::plugins::wait_until(&mut app, "the Tasks page draws its filters", |app| {
        app.plugin_frame().page(PAGE) != before.as_ref()
    });

    assert_eq!(held.page(PAGE), before.as_ref());
    assert!(matches!(app.plugin_frame().page(PAGE), Some(Ok(_))));
}

#[test]
fn turning_a_plugin_off_takes_its_pages_out_of_the_next_frame() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let held = app.plugin_frame();

    assert!(app.act_on_plugin("tasks", PluginAction::SetEnabled(false)));

    let next = app.plugin_frame();
    assert!(next.pages().iter().all(|(id, _)| id != PAGE));
    assert_eq!(next.page(PAGE), None);
    assert_eq!(next.sidebar(PAGE), None);
    assert!(
        app.plugin_tools()
            .iter()
            .all(|tool| tool.plugin_id != "tasks")
    );
    // The frame the window held before keeps what it showed.
    assert!(held.page(PAGE).is_some());
}

#[test]
fn an_action_that_fails_says_why_in_one_notice_titled_for_the_action() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();

    assert!(!app.act_on_plugin("hello", PluginAction::Restart));
    assert_eq!(
        support::notice(&app),
        Some((
            "Couldn't start the plugin".to_owned(),
            "This plugin isn't on in this workspace.".to_owned()
        ))
    );

    assert!(!app.act_on_plugin("hello", PluginAction::CheckForUpdate));
    assert_eq!(
        support::notice(&app),
        Some((
            "Couldn't check for updates".to_owned(),
            "This plugin isn't installed on this device.".to_owned()
        ))
    );
}

#[test]
fn a_page_nobody_looks_at_waits_and_shows_what_changed_once_someone_does() {
    let fixture = Fixture::new(&[]);
    let mut app = fixture.app();
    let Some(_folder) = with_tasks(&mut app) else {
        return;
    };
    let root = std::path::PathBuf::from(app.workspace().unwrap().root());
    let write = |suffix: &str, name: &str| {
        let bytes = tasks::task_file(suffix, "status: todo\n", "2026-10-01T10:00:00Z");
        support::write(&root, &format!("Tasks/{name}.md"), &bytes);
    };
    let counts = |app: &app_core::App| -> Vec<Option<String>> {
        let lists = tasks::sidebar(app).into_iter();
        lists
            .flat_map(|list| list.items)
            .map(|(_, _, detail)| detail)
            .collect()
    };
    let mut shown = counts(&app);

    // Tests read the page only where they say so, as a window does.
    write(tasks::A, "Rake");
    support::plugins::wait_until(&mut app, "the sidebar counts a task", |app| {
        counts(app) != shown
    });
    shown = counts(&app);
    let before = app.plugin_work_for_testing(PAGE).draws;
    for (suffix, name) in [(tasks::B, "Sow"), (tasks::C, "Water"), (tasks::D, "Prune")] {
        write(suffix, name);
        support::plugins::wait_until(&mut app, "the sidebar counts one more", |app| {
            counts(app) != shown
        });
        shown = counts(&app);
    }
    assert_eq!(app.plugin_work_for_testing(PAGE).draws, before);

    // Another window opens the page. The first look has it drawn.
    let mut second = app.new_window().expect("a workspace is open");
    tasks::page(&second);
    support::plugins::wait_until(&mut second, "the page is up to date", |app| {
        !app.is_plugin_work_pending()
    });
    choose_all(&mut second);
    let labels = tasks::labels(&second);
    for name in ["Rake", "Sow", "Water", "Prune"] {
        assert!(labels.contains(&name.to_owned()), "{name} in {labels:?}");
    }
    // The first window's frame has it too.
    support::settle(&mut app);
    assert_eq!(tasks::labels(&app), labels);
}

fn choose_all(app: &mut app_core::App) {
    tasks::choose(app, "views", "view:all");
}
