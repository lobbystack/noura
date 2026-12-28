//! The Calendar plugin through AccessKit: the page's Previous, Today and
//! Next buttons and View choice, today's cell marked as the current date,
//! entries on the grid labeled with their title and their time on this
//! device's clock, the popover a click on an entry opens beside it, which
//! Escape and a click outside close, where an event's title, date, time
//! and calendar change in place and a meeting's Open opens it, and the
//! sidebar's calendars, whose checkboxes hide their entries. The fake
//! system keeps Toronto's time zone and US English, and its clock reads
//! 11:00 on Wednesday 21 October 2026.

use crate::support;
use app_core::InputValue;
use egui::{
    Event, Key, Modifiers,
    accesskit::{AriaCurrent, Role},
};
use egui_kittest::kittest::{NodeT, Queryable};
use support::{
    kit::{Ui, labels, not_saved, send_late, type_while_held},
    press, press_with,
    scenes::{self, HOME_CALENDAR, Scene},
    settle, wait_until,
};

/// The Calendar page in the rail.
const CALENDAR_PAGE: &str = "plugin:calendar:calendar";

fn press_button(harness: &mut Ui, label: &str) {
    harness.get_by_role_and_label(Role::Button, label).click();
    settle(harness);
}

/// The labels of the entries in the grid's cell `cell`.
fn entries_in(harness: &Ui, cell: &str) -> Vec<String> {
    labels(
        harness
            .get_by_role_and_label(Role::Grid, "Calendar")
            .get_by_role_and_label(Role::Cell, cell)
            .query_all_by_role(Role::Button),
    )
}

/// The labels of the grid's nodes with `role` that are the current date.
fn today_in(harness: &Ui, role: Role) -> Vec<String> {
    labels(
        harness
            .get_by_role_and_label(Role::Grid, "Calendar")
            .get_all_by_role(role)
            .filter(|node| node.accesskit_node().aria_current() == Some(AriaCurrent::Date)),
    )
}

#[test]
fn the_page_labels_its_buttons_its_view_choice_and_its_entries() {
    let Some(Scene { mut harness, .. }) = scenes::build("calendar-page") else {
        return;
    };

    for button in ["Previous month", "Today", "Next month"] {
        harness.get_by_role_and_label(Role::Button, button);
    }
    let view = harness.get_by_role_and_label(Role::RadioGroup, "View");
    assert_eq!(
        labels(view.get_all_by_role(Role::RadioButton)),
        ["Month", "Week", "Day"]
    );
    // The page's title is the month it shows, said once; the tab and the
    // rail say Calendar.
    let headings = labels(harness.query_all(egui_kittest::kittest::By::new().role(Role::Heading)));
    assert_eq!(
        headings
            .iter()
            .filter(|heading| *heading == "October 2026")
            .count(),
        1,
        "{headings:?}"
    );
    assert!(
        !headings.iter().any(|heading| heading == "Calendar"),
        "{headings:?}"
    );
    assert_eq!(
        entries_in(&harness, "Wednesday, October 21, 2026"),
        ["Retreat, all day", "Standup, 9:00 AM–9:30 AM"]
    );
    assert_eq!(
        today_in(&harness, Role::Cell),
        ["Wednesday, October 21, 2026"]
    );
    assert!(harness.unnamed_widgets().is_empty());

    harness
        .get_by_role_and_label(Role::RadioButton, "Week")
        .click();
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Next week")
            .is_some()
    });
    harness.get_by_role_and_label(Role::Button, "Previous week");
    let headers = labels(
        harness
            .get_by_role_and_label(Role::Grid, "Calendar")
            .get_all_by_role(Role::ColumnHeader),
    );
    assert_eq!(
        headers.first().map(String::as_str),
        Some("Sunday, October 18, 2026")
    );
    assert_eq!(
        today_in(&harness, Role::ColumnHeader),
        ["Wednesday, October 21, 2026"]
    );
    assert!(today_in(&harness, Role::Cell).is_empty());

    press_button(&mut harness, "Next week");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Grid, "Calendar")
            .is_some_and(|grid| {
                labels(grid.get_all_by_role(Role::ColumnHeader))
                    .first()
                    .is_some_and(|first| first == "Sunday, October 25, 2026")
            })
    });
}

#[test]
fn the_period_title_gives_way_to_the_buttons_in_a_narrow_window() {
    let Some(Scene { mut harness, .. }) = scenes::build("calendar-page") else {
        return;
    };
    let title = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Heading, "October 2026")
            .get_by_role(Role::Label)
            .rect()
    };
    let new_event = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::Button, "New event")
            .rect()
    };
    assert!(title(&harness).right() < new_event(&harness).left());

    harness.set_size(egui::vec2(820.0, 700.0));
    settle(&mut harness);
    assert!(
        title(&harness).right() < new_event(&harness).left(),
        "{:?} before {:?}",
        title(&harness),
        new_event(&harness)
    );
}

/// The text the window painted, each with whether it was cut short.
fn painted(harness: &Ui) -> Vec<(String, bool)> {
    fn collect(shape: &egui::Shape, found: &mut Vec<(String, bool)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, found)),
            egui::Shape::Text(shape) => {
                found.push((shape.galley.job.text.clone(), shape.galley.elided));
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &harness.output().shapes {
        collect(&clipped.shape, &mut found);
    }
    found
}

/// A week's entry shows both its times, its start alone where it's too
/// narrow for both, or neither, and never part of one.
#[test]
fn a_weeks_times_are_never_cut_short() {
    let Some(Scene { mut harness, .. }) = scenes::build("calendar-page") else {
        return;
    };
    harness
        .get_by_role_and_label(Role::RadioButton, "Week")
        .click();
    settle(&mut harness);
    let mut seen = std::collections::BTreeSet::new();
    for width in [1500.0, 1200.0, 1000.0, 860.0] {
        harness.set_size(egui::vec2(width, 800.0));
        settle(&mut harness);
        for (text, cut) in painted(&harness) {
            if text.starts_with("10:00 AM") {
                assert!(!cut, "{text} at {width}");
                seen.insert(text);
            }
        }
    }
    assert!(seen.contains("10:00 AM\u{2013}11:00 AM"), "{seen:?}");
    assert!(seen.contains("10:00 AM"), "{seen:?}");
}

/// A title with no room for its month's whole name shortens that, and
/// keeps its year.
#[test]
fn a_period_title_short_of_room_shortens_its_month_and_keeps_its_year() {
    let Some(Scene { mut harness, .. }) = scenes::build("calendar-page") else {
        return;
    };
    press_button(&mut harness, "Next month");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Heading, "November 2026")
            .is_some()
    });
    let title = |harness: &Ui| {
        painted(harness)
            .into_iter()
            .map(|(text, _)| text)
            .find(|text| text.starts_with("Nov") && text.contains("20"))
    };
    assert_eq!(title(&harness).as_deref(), Some("November 2026"));
    let mut widths = (560..1000).rev().step_by(20);
    let short = widths.find_map(|width| {
        harness.set_size(egui::vec2(width as f32, 700.0));
        settle(&mut harness);
        title(&harness).filter(|text| text != "November 2026")
    });
    assert_eq!(short.as_deref(), Some("Nov 2026"));
}

/// The popover named `label`, if it shows.
fn popover<'a>(harness: &'a Ui, label: &'a str) -> Option<egui_kittest::Node<'a>> {
    harness.query_by_role_and_label(Role::Dialog, label)
}

/// Click the entry labeled `label` on the grid, on its first day.
fn click_entry(harness: &mut Ui, label: &str) {
    harness
        .query_all_by_label(label)
        .next()
        .expect("the entry shows")
        .scroll_to_me();
    settle(harness);
    harness
        .query_all_by_label(label)
        .next()
        .expect("the entry shows")
        .click();
    settle(harness);
}

/// Click the empty header before New event, outside the popovers.
fn click_outside(harness: &mut Ui) {
    let button = harness
        .get_by_role_and_label(Role::Button, "New event")
        .rect();
    let at = button.left_center() - egui::vec2(80.0, 0.0);
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(harness);
}

fn type_text(harness: &mut Ui, text: &str) {
    harness.event(Event::Text(text.to_owned()));
    settle(harness);
}

#[test]
fn a_click_opens_an_entrys_popover_which_escape_and_a_click_outside_close() {
    let Some(Scene { mut harness, .. }) = scenes::build("calendar-page") else {
        return;
    };
    let standup = "Standup, 9:00 AM–9:30 AM";
    assert!(popover(&harness, "Standup").is_none());

    click_entry(&mut harness, standup);
    wait_until(&mut harness, |harness| {
        popover(harness, "Standup").is_some()
    });
    // It says what the entry is in words, with no table of properties.
    let details = popover(&harness, "Standup").unwrap();
    details.get_by_label("Task");
    details.get_by_label("Today, 9:00 AM to 9:30 AM");
    details.get_by_label("To do");
    details.get_by_role_and_label(Role::Button, "Open");
    assert!(details.query_by_role(Role::Table).is_none());
    // It floats beside the entry, which stays in sight: under it in this
    // narrow window.
    let entry = harness.get_by_label(standup).rect();
    let shown = popover(&harness, "Standup")
        .unwrap()
        .get_by_label("Task")
        .rect();
    assert!(shown.top() > entry.bottom(), "{shown:?} beside {entry:?}");
    assert!(harness.unnamed_widgets().is_empty());

    press(&mut harness, Key::Escape);
    wait_until(&mut harness, |harness| {
        popover(harness, "Standup").is_none()
    });

    click_entry(&mut harness, standup);
    wait_until(&mut harness, |harness| {
        popover(harness, "Standup").is_some()
    });
    click_outside(&mut harness);
    wait_until(&mut harness, |harness| {
        popover(harness, "Standup").is_none()
    });

    // A click on another entry closes this popover and opens that one.
    click_entry(&mut harness, standup);
    wait_until(&mut harness, |harness| {
        popover(harness, "Standup").is_some()
    });
    click_entry(&mut harness, "Retreat, all day");
    wait_until(&mut harness, |harness| {
        popover(harness, "Standup").is_none() && popover(harness, "Retreat").is_some()
    });
}

/// The press closes the popover, and the plugin may show the next entry's
/// while the window still ends the pass that drew none.
#[test]
fn a_popover_that_opens_as_another_closes_stays_open() {
    let Some(Scene { mut harness, .. }) = scenes::build("calendar-page") else {
        return;
    };
    click_entry(&mut harness, "Standup, 9:00 AM–9:30 AM");
    wait_until(&mut harness, |harness| {
        popover(harness, "Standup").is_some()
    });
    let retreat = harness
        .query_all_by_label("Retreat, all day")
        .next()
        .expect("the entry shows")
        .rect()
        .center();
    let app = harness.state_mut().app_mut();
    app.answer_plugin_events_at_once_for_testing(true);
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: retreat,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.step();
        assert!(popover(&harness, "Standup").is_none() || pressed);
    }
    settle(&mut harness);
    assert!(popover(&harness, "Standup").is_none());
    assert!(popover(&harness, "Retreat").is_some());
}

#[test]
fn escape_puts_back_a_title_then_closes_settings_over_a_popover_then_the_popover() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let garden = folder;
    let title = |harness: &Ui| {
        harness
            .get_by_role_and_label(Role::TextInput, "Title")
            .accesskit_node()
            .value()
    };
    click_entry(&mut harness, "Dentist, 10:00 AM–11:00 AM");
    wait_until(&mut harness, |harness| {
        popover(harness, "Dentist").is_some()
    });

    // The title's field takes Escape: it puts the title back, and the
    // popover stays.
    harness
        .get_by_role_and_label(Role::TextInput, "Title")
        .click();
    settle(&mut harness);
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "Checkup");
    press(&mut harness, Key::Escape);
    assert!(popover(&harness, "Dentist").is_some());
    assert_eq!(title(&harness).as_deref(), Some("Dentist"));

    // Settings over the popover closes first.
    harness.state_mut().app_mut().open_settings();
    settle(&mut harness);
    assert!(popover(&harness, "Settings").is_some());
    press(&mut harness, Key::Escape);
    assert!(popover(&harness, "Settings").is_none());
    assert!(popover(&harness, "Dentist").is_some());

    // Then the popover closes, and the page stays.
    press(&mut harness, Key::Escape);
    wait_until(&mut harness, |harness| {
        popover(harness, "Dentist").is_none()
    });
    harness.get_by_role_and_label(Role::Grid, "Calendar");
    assert!(garden.join("Events/Dentist.md").exists());
    assert!(!garden.join("Events/Checkup.md").exists());
}

/// Press New event and wait for its popover.
fn new_event(harness: &mut Ui) {
    press_button(harness, "New event");
    wait_until(harness, |harness| popover(harness, "New event").is_some());
    settle(harness);
}

fn go_to_files(harness: &mut Ui) {
    harness
        .state_mut()
        .app_mut()
        .open_page(app_core::FILES_PAGE, app_core::OpenAs::Preview);
    settle(harness);
}

fn go_to_calendar(harness: &mut Ui) {
    harness
        .state_mut()
        .app_mut()
        .open_page("plugin:calendar:calendar", app_core::OpenAs::Preview);
    settle(harness);
}

#[test]
fn typing_names_a_new_event_at_once_and_leaving_it_untouched_keeps_nothing() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let events = || {
        let mut names: Vec<_> = std::fs::read_dir(folder.join("Events"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    let before = events();

    // Escape leaves the title, then closes the popover; a click outside
    // or going to another page closes it at once.
    for leave in ["Escape", "a click outside", "another page"] {
        new_event(&mut harness);
        let title = harness.get_by_role_and_label(Role::TextInput, "Title");
        assert!(title.is_focused(), "{leave}");
        match leave {
            "Escape" => {
                press(&mut harness, Key::Escape);
                press(&mut harness, Key::Escape);
            }
            "a click outside" => click_outside(&mut harness),
            _ => {
                go_to_files(&mut harness);
                go_to_calendar(&mut harness);
            }
        }
        wait_until(&mut harness, |harness| {
            popover(harness, "New event").is_none()
        });
        assert_eq!(events(), before, "{leave}");
    }

    // What you type replaces the title, with nothing to select first.
    new_event(&mut harness);
    type_text(&mut harness, "Lunch");
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |_| folder.join("Events/Lunch.md").exists());
    assert_eq!(events().len(), before.len() + 1);

    // A title you typed is kept when you leave the page before Return.
    press(&mut harness, Key::Escape);
    wait_until(&mut harness, |harness| popover(harness, "Lunch").is_none());
    new_event(&mut harness);
    type_text(&mut harness, "Walk");
    go_to_files(&mut harness);
    wait_until(&mut harness, |_| folder.join("Events/Walk.md").exists());
    go_to_calendar(&mut harness);
    assert!(popover(&harness, "Walk").is_none());

    // The next event starts from its own title.
    new_event(&mut harness);
    let title = harness.get_by_role_and_label(Role::TextInput, "Title");
    assert_eq!(title.value().as_deref(), Some("New event"));
}

#[test]
fn an_events_popover_changes_its_title_date_time_and_calendar_in_place() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let file = |path: &str| std::fs::read_to_string(folder.join(path)).ok();
    let shown = |harness: &Ui, picker: &str| {
        harness
            .get_by_role_and_label(Role::Button, picker)
            .accesskit_node()
            .value()
    };
    click_entry(&mut harness, "Dentist, 10:00 AM–11:00 AM");
    wait_until(&mut harness, |harness| {
        popover(harness, "Dentist").is_some()
    });
    assert_eq!(shown(&harness, "Calendar").as_deref(), Some("Work"));
    assert_eq!(shown(&harness, "Starts").as_deref(), Some("10:00 AM"));
    assert_eq!(shown(&harness, "Ends").as_deref(), Some("11:00 AM"));

    // Return sends the title, which renames the file.
    harness
        .get_by_role_and_label(Role::TextInput, "Title")
        .click();
    settle(&mut harness);
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "Dentist visit");
    press(&mut harness, Key::Enter);
    wait_until(&mut harness, |_| file("Events/Dentist visit.md").is_some());

    // The date picker moves it to Friday at the same time.
    harness.get_by_role_and_label(Role::Button, "Date").click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Friday, October 23, 2026")
        .click();
    wait_until(&mut harness, |_| {
        file("Events/Dentist visit.md")
            .is_some_and(|text| text.contains("start: 2026-10-23T10:00:00-04:00\n"))
    });

    // The start time keeps its hour long.
    wait_until(&mut harness, |harness| {
        popover(harness, "Dentist visit").is_some()
    });
    harness
        .get_by_role_and_label(Role::Button, "Starts")
        .click();
    settle(&mut harness);
    // The menu of times scrolls to the chosen one, so a later time needs
    // scrolling to.
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "1:30 PM")
        .scroll_to_me();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "1:30 PM")
        .click();
    wait_until(&mut harness, |_| {
        file("Events/Dentist visit.md").is_some_and(|text| {
            text.contains("start: 2026-10-23T13:30:00-04:00\nend: 2026-10-23T14:30:00-04:00\n")
        })
    });

    // The calendar's menu moves it to Home.
    harness
        .get_by_role_and_label(Role::Button, "Calendar")
        .click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "Home")
        .click();
    wait_until(&mut harness, |_| {
        file("Events/Dentist visit.md")
            .is_some_and(|text| text.contains(&format!("calendar: {HOME_CALENDAR}\n")))
    });
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, "Calendar")
            .and_then(|picker| picker.accesskit_node().value())
            .as_deref()
            == Some("Home")
    });

    // A click outside sends the title you typed before it closes the
    // popover.
    harness
        .get_by_role_and_label(Role::TextInput, "Title")
        .click();
    settle(&mut harness);
    press_with(&mut harness, Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "Checkup");
    click_outside(&mut harness);
    wait_until(&mut harness, |harness| {
        file("Events/Checkup.md").is_some() && popover(harness, "Checkup").is_none()
    });
}

#[test]
fn an_events_note_takes_edits_before_a_link_after_an_accent() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let path = folder.join("Events/Dentist.md");
    let event = std::fs::read_to_string(&path).unwrap();
    let end = event.rfind("---\n").unwrap() + 4;
    std::fs::write(
        &path,
        format!("{}abé[[Beds]] 🌱[[Beds|plan é]]", &event[..end]),
    )
    .unwrap();
    click_entry(&mut harness, "Dentist, 10:00 AM–11:00 AM");
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Link, "Beds")
            .is_some()
    });
    crate::tasks::edit_before_links(&mut harness, "Notes");
}

#[test]
fn a_meetings_popover_says_who_comes_and_open_opens_it() {
    let Some(Scene { mut harness, .. }) = scenes::build("calendar-page") else {
        return;
    };
    click_entry(&mut harness, "Sync, 10:00 AM–10:30 AM");
    wait_until(&mut harness, |harness| popover(harness, "Sync").is_some());
    let details = popover(&harness, "Sync").unwrap();
    details.get_by_label("Meeting");
    details.get_by_label("Friday, 10:00 AM to 10:30 AM");
    details.get_by_label("With Ada and Grace");

    details.get_by_role_and_label(Role::Button, "Open").click();
    wait_until(&mut harness, |harness| {
        harness
            .state()
            .app()
            .active_tab()
            .is_some_and(|tab| tab.title() == "Sync")
    });
}

fn checked(harness: &Ui, label: &str) -> bool {
    harness
        .get_by_role_and_label(Role::CheckBox, label)
        .accesskit_node()
        .toggled()
        == Some(egui::accesskit::Toggled::True)
}

#[test]
fn the_sidebar_lists_calendars_whose_checkboxes_hide_their_entries() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let thursday = "Thursday, October 22, 2026";
    let dentist = "Dentist, 10:00 AM–11:00 AM";

    let calendars = harness.get_by_role_and_label(Role::ListBox, "Calendars");
    assert_eq!(
        labels(calendars.get_all_by_role(Role::ListBoxOption)),
        ["Home", "Work", "Meetings", "Projects", "Tasks"]
    );
    // One heading for them all, then New calendar right under the last.
    for other in ["Other", "Autres", "Otros"] {
        assert!(harness.query_by_label(other).is_none(), "{other}");
    }
    let last = harness.get_by_role_and_label(Role::ListBoxOption, "Tasks");
    let new = harness.get_by_role_and_label(Role::Button, "New calendar");
    let gap = new.rect().top() - last.rect().bottom();
    assert!((0.0..8.0).contains(&gap), "{gap}");
    for calendar in ["Home", "Work", "Meetings", "Projects", "Tasks"] {
        assert!(checked(&harness, calendar), "{calendar}");
    }
    harness.get_by_role_and_label(Role::Button, "New calendar");
    assert_eq!(entries_in(&harness, thursday), [dentist]);
    assert!(harness.unnamed_widgets().is_empty());

    harness
        .get_by_role_and_label(Role::CheckBox, "Work")
        .click();
    wait_until(&mut harness, |harness| {
        !checked(harness, "Work") && entries_in(harness, thursday).is_empty()
    });
    let settings = folder.join(".noura/settings/calendar.yaml");
    let written = std::fs::read_to_string(settings).expect("the settings file holds it");
    assert!(
        written.contains("hidden_calendars:\n- calendar_01jbcdefghjkmnpqrstvwxyz0c\n"),
        "{written}"
    );
    // Hiding the built-in Tasks takes the task off the grid too.
    harness
        .get_by_role_and_label(Role::CheckBox, "Tasks")
        .click();
    wait_until(&mut harness, |harness| {
        !checked(harness, "Tasks")
            && entries_in(harness, "Wednesday, October 21, 2026") == ["Retreat, all day"]
    });

    harness
        .get_by_role_and_label(Role::CheckBox, "Work")
        .click();
    wait_until(&mut harness, |harness| {
        checked(harness, "Work") && entries_in(harness, thursday) == [dentist]
    });
}

/// The keyboard reaches the built-in calendars after yours, and what you
/// hide stays hidden while the section is folded.
#[test]
fn the_keyboard_and_a_folded_section_work_for_the_built_in_calendars_too() {
    let Some(Scene { mut harness, .. }) = scenes::build("calendar-page") else {
        return;
    };
    let row = |harness: &Ui, name: &str| {
        harness
            .get_by_role_and_label(Role::ListBoxOption, name)
            .is_focused()
    };
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Work")
        .click();
    settle(&mut harness);
    press(&mut harness, Key::End);
    settle(&mut harness);
    assert!(row(&harness, "Tasks"));
    press(&mut harness, Key::Space);
    wait_until(&mut harness, |harness| !checked(harness, "Tasks"));

    for _ in 0..2 {
        harness
            .get_by_role_and_label(Role::Button, "Calendars")
            .click();
        settle(&mut harness);
    }
    assert!(!checked(&harness, "Tasks"));
    assert!(checked(&harness, "Meetings"));
    harness
        .get_by_role_and_label(Role::Button, "Calendars")
        .click();
    settle(&mut harness);
    for calendar in ["Work", "Tasks"] {
        assert!(
            harness
                .query_by_role_and_label(Role::CheckBox, calendar)
                .is_none(),
            "{calendar} folds with the section"
        );
    }
}

/// Deleting a calendar with events asks beside it, over the page, and
/// Escape or another page takes the question away.
#[test]
fn deleting_a_calendar_asks_beside_it_and_moves_nothing() {
    let Some(Scene { mut harness, .. }) = scenes::build("studio-calendar") else {
        return;
    };
    go_to_calendar(&mut harness);
    let calendar = |harness: &Ui, name: &str| {
        harness
            .get_by_role_and_label(Role::ListBox, "Calendars")
            .get_by_role_and_label(Role::ListBoxOption, name)
            .rect()
    };
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::ListBox, "Calendars")
            .is_some()
    });
    let before = (
        calendar(&harness, "Work"),
        harness.get_by_role_and_label(Role::Grid, "Calendar").rect(),
    );
    let question = "Delete \u{201c}Family\u{201d}?";
    for leave in ["Escape", "another page"] {
        harness
            .get_by_role_and_label(Role::ListBox, "Calendars")
            .get_by_role_and_label(Role::ListBoxOption, "Family")
            .click_secondary();
        settle(&mut harness);
        let item = harness.get_by_role_and_label(Role::MenuItem, "Delete");
        let pressed = item.rect().center();
        item.click();
        wait_until(&mut harness, |harness| popover(harness, question).is_some());
        settle(&mut harness);
        let after = (
            calendar(&harness, "Work"),
            harness.get_by_role_and_label(Role::Grid, "Calendar").rect(),
        );
        assert_eq!(after, before);
        let asked = popover(&harness, question).unwrap();
        let delete = asked.get_by_role_and_label(Role::Button, "Delete").rect();
        let cancel = asked.get_by_role_and_label(Role::Button, "Cancel").rect();
        assert!(asked.rect().contains_rect(delete), "{delete:?} is cut off");
        assert!(cancel.right() < delete.left() && cancel.top() == delete.top());
        assert!(delete.width() > 40.0, "{delete:?} has no room for its name");
        assert!(!delete.contains(pressed), "{pressed:?} in {delete:?}");

        if leave == "Escape" {
            press(&mut harness, Key::Escape);
        } else {
            go_to_files(&mut harness);
            go_to_calendar(&mut harness);
        }
        wait_until(&mut harness, |harness| popover(harness, question).is_none());
    }
}

#[test]
fn text_you_type_in_an_event_never_overwrites_a_change_made_elsewhere() {
    let Some(Scene {
        mut harness,
        folder,
        ..
    }) = scenes::build("calendar-page")
    else {
        return;
    };
    let harness = &mut harness;
    let path = folder.join("Events/Dentist.md");
    let file = || std::fs::read_to_string(&path).unwrap();
    click_entry(harness, "Dentist, 10:00 AM–11:00 AM");
    wait_until(harness, |harness| popover(harness, "Dentist").is_some());

    // Another app writes the file between the key that sends your text and
    // the plugin's answer.
    let notes = (Role::MultilineTextInput, "Notes");
    type_while_held(harness, CALENDAR_PAGE, notes, "Mine.");
    std::fs::write(&path, file() + "Theirs.\n").unwrap();
    harness
        .state()
        .app()
        .pause_plugin_for_testing(CALENDAR_PAGE, false);
    not_saved(harness);
    wait_until(harness, |harness| {
        harness
            .query_by_role_and_label(Role::MultilineTextInput, "Notes")
            .and_then(|field| field.value())
            .is_some_and(|value| value.trim() == "Theirs.")
    });
    assert!(file().ends_with("---\nTheirs.\n"));

    // Your text leaves its field just before the window shows a change the
    // plugin drew already.
    let late = InputValue::Multiline("Late.".to_owned());
    send_late(harness, CALENDAR_PAGE, "event-notes:", late, "");
    not_saved(harness);
    assert!(file().ends_with("---\nTheirs.\n"));

    // The same for a title, which another app changed by renaming the file.
    let title = (Role::TextInput, "Title");
    type_while_held(harness, CALENDAR_PAGE, title, "Mine");
    std::fs::rename(&path, folder.join("Events/Theirs.md")).unwrap();
    harness
        .state()
        .app()
        .pause_plugin_for_testing(CALENDAR_PAGE, false);
    wait_until(harness, |harness| popover(harness, "Theirs").is_some());
    assert!(folder.join("Events/Theirs.md").exists());
    assert!(!folder.join("Events/Mine.md").exists());
    wait_until(harness, |harness| harness.state().app().notice().is_some());
    harness.state_mut().app_mut().dismiss_notice();

    // Another app deleted the event, so there's nothing to save it in.
    type_while_held(harness, CALENDAR_PAGE, title, "Mine");
    std::fs::remove_file(folder.join("Events/Theirs.md")).unwrap();
    harness
        .state()
        .app()
        .pause_plugin_for_testing(CALENDAR_PAGE, false);
    not_saved(harness);
    assert!(!folder.join("Events/Mine.md").exists());
}
