//! What you type belongs to the task, the event or the Orb you typed it in.
//! Leaving a field with a click on another one saves it there, whichever way
//! round the two are and however long the mouse button stays down, and the
//! other one's file and field stay as they were.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use app_core::{OpenAs, PluginAction, PluginEvent, PluginNaming, PluginPlace, Target, ViewNode};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, accesskit::Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::support::{
    FakePicker, files, harness, kit,
    kit::Ui,
    plugins, press, press_with, read_only,
    scenes::{self, Scene},
    settle, test_window, wait_until,
};

/// How many frames of a 60th of a second the mouse button stays down: a
/// press and a release in one frame, a tap on a trackpad, and slower clicks.
const FRAMES: [usize; 4] = [0, 1, 5, 12];

const TASKS_PAGE: &str = "plugin:tasks:tasks";
const OWN: &str = "Read the manual";
const OWN_ID: &str = "task_01jbcdefghjkmnpqrstvwxyz0b";
const OTHER: &str = "Water the beds";
const OTHER_ID: &str = "task_01jbcdefghjkmnpqrstvwxyz0a";

/// Click at `at` with the mouse button down for `frames` frames, and wait
/// for what it does.
fn click_for(ui: &mut Ui, at: Pos2, frames: usize) {
    click_without_waiting(ui, at, frames);
    settle(ui);
}

/// The click alone, for a plugin that can't answer yet.
fn click_without_waiting(ui: &mut Ui, at: Pos2, frames: usize) {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    // egui's clock and the real one, by which the plugin answers, both go 60
    // frames a second.
    let mut time = ui.ctx.input(|input| input.time);
    let mut frames_go_by = |ui: &mut Ui, frames: usize| {
        for _ in 0..frames {
            std::thread::sleep(Duration::from_micros(16_667));
            time += 1.0 / 60.0;
            ui.input_mut().time = Some(time);
            ui.step();
        }
    };
    ui.input_mut().events.push(Event::PointerMoved(at));
    frames_go_by(ui, 4);
    ui.input_mut().events.push(button(true));
    frames_go_by(ui, frames);
    ui.input_mut().events.push(button(false));
    frames_go_by(ui, 4);
    // From here egui counts its own time again.
    ui.input_mut().time = None;
}

/// Every file under `folder` but Noura's own, with its bytes.
pub(crate) fn contents(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let (mut found, mut folders) = (BTreeMap::new(), vec![folder.to_owned()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != ".noura") {
                    folders.push(path);
                }
            } else {
                found.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    found
}

/// The field `label` in the page, by its role.
fn field<'a>(ui: &'a Ui, label: &'a str) -> egui_kittest::Node<'a> {
    let role = match label {
        "Description" | "Notes" | "Body" => Role::MultilineTextInput,
        _ => Role::TextInput,
    };
    ui.get_by_role_and_label(role, label)
}

/// What the field `label` holds, once it shows.
fn held(ui: &Ui, label: &str) -> Option<String> {
    let role = match label {
        "Description" | "Notes" | "Body" => Role::MultilineTextInput,
        _ => Role::TextInput,
    };
    ui.query_by_role_and_label(role, label)
        .map(|field| field.value().unwrap_or_default())
}

/// Type `text` over what the field `label` holds, and stay in it.
fn type_over(ui: &mut Ui, label: &str, text: &str) {
    field(ui, label).click();
    settle(ui);
    press_with(ui, Modifiers::COMMAND, Key::A);
    if text.is_empty() {
        press(ui, Key::Backspace);
    } else {
        ui.event(Event::Text(text.to_owned()));
        settle(ui);
    }
}

/// The Tasks page on the two tasks of the scene, both with `body`.
fn tasks(body: &str) -> Option<Scene> {
    let mut scene = scenes::build("tasks-page")?;
    for (name, id, properties) in [(OWN, "b", "status: todo\n"), (OTHER, "a", "status: todo\n")] {
        let file = files::task(id, properties, body);
        std::fs::write(scene.folder.join(format!("tasks/{name}.md")), file).unwrap();
    }
    let ui = &mut scene.harness;
    ui.get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    wait_until(ui, |ui| {
        [OWN, OTHER].iter().all(|name| {
            ui.query_by_role_and_label(Role::ListBoxOption, name)
                .is_some()
        })
    });
    Some(scene)
}

/// Where a click on the task `name` in the list lands.
fn row(ui: &Ui, name: &str) -> Pos2 {
    let row = ui.get_by_role_and_label(Role::ListBoxOption, name).rect();
    row.left_center() + vec2(120.0, 0.0)
}

/// Select the task `name`, whose title then shows.
fn select_task(ui: &mut Ui, name: &str) {
    let at = row(ui, name);
    click_for(ui, at, 3);
    wait_until(ui, |ui| held(ui, "Title").as_deref() == Some(name));
}

fn task_path(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("tasks/{name}.md"))
}

/// Whether every file in `after` but `own` is as it was `before`.
#[track_caller]
fn assert_only(own: &Path, before: &BTreeMap<PathBuf, Vec<u8>>, folder: &Path) {
    let mut before = before.clone();
    let mut after = contents(folder);
    before.remove(own);
    after.remove(own);
    assert!(before == after, "a click wrote another file than {own:?}");
}

#[test]
fn what_you_type_in_a_task_stays_there_when_you_click_another() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    for label in ["Description", "Assignee"] {
        let old = if label == "Description" { "Same." } else { "" };
        for (own, other) in [(OWN, OTHER), (OTHER, OWN)] {
            for frames in FRAMES {
                let typed = format!("{label} of {own}, {frames}");
                select_task(ui, own);
                let before = contents(&folder);
                type_over(ui, label, &typed);
                let at = row(ui, other);
                click_for(ui, at, frames);

                let path = task_path(&folder, own);
                wait_until(ui, |_| {
                    std::fs::read_to_string(&path).unwrap().contains(&typed)
                });
                assert_only(&path, &before, &folder);
                // The other one's field shows its own text, though it was the
                // same as the first one's.
                assert_eq!(held(ui, "Title").as_deref(), Some(other));
                assert_eq!(held(ui, label).as_deref(), Some(old), "{typed}");

                // Undo there has nothing to take back, and leaving it saves
                // nothing.
                let saved = contents(&folder);
                field(ui, label).click();
                settle(ui);
                press_with(ui, Modifiers::COMMAND, Key::Z);
                assert_eq!(held(ui, label).as_deref(), Some(old), "{typed}");
                let at = row(ui, own);
                click_for(ui, at, frames);
                assert!(contents(&folder) == saved, "{typed}");

                // Back in the first one, undo brings back what it held.
                assert_eq!(held(ui, label).as_deref(), Some(typed.as_str()));
                field(ui, label).click();
                settle(ui);
                press_with(ui, Modifiers::COMMAND, Key::Z);
                assert_eq!(held(ui, label).as_deref(), Some(old), "{typed}");
                let at = row(ui, other);
                click_for(ui, at, frames);
                wait_until(ui, |_| {
                    !std::fs::read_to_string(&path).unwrap().contains(&typed)
                });
                assert_only(&path, &saved, &folder);
            }
        }
    }
}

#[test]
fn a_title_you_leave_for_another_task_renames_the_one_you_typed_it_in() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let mut names = [OWN.to_owned(), OTHER.to_owned()];
    for own in [0, 1] {
        for frames in FRAMES {
            let other = names[1 - own].clone();
            select_task(ui, &names[own]);
            let before = contents(&folder);
            let typed = format!("Renamed {own} {frames}");
            type_over(ui, "Title", &typed);
            let at = row(ui, &other);
            click_for(ui, at, frames);

            let old = std::mem::replace(&mut names[own], typed.clone());
            wait_until(ui, |_| !task_path(&folder, &old).exists());
            let mut renamed = before.clone();
            let bytes = renamed.remove(&task_path(&folder, &old)).unwrap();
            renamed.insert(task_path(&folder, &typed), bytes);
            let after = contents(&folder);
            assert!(
                after.keys().eq(renamed.keys()),
                "{typed}: {:?}",
                after.keys()
            );
            assert_only(&task_path(&folder, &typed), &renamed, &folder);
            wait_until(ui, |ui| held(ui, "Title").as_deref() == Some(&other));
        }
    }
}

#[test]
fn a_subtask_s_new_name_stays_in_its_task_when_you_click_another() {
    let Some(mut scene) = tasks("Same.\n\n- [ ] Sand\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    for (own, other) in [(OWN, OTHER), (OTHER, OWN)] {
        let mut old = "Sand".to_owned();
        for frames in FRAMES {
            select_task(ui, own);
            wait_until(ui, |ui| {
                ui.query_by_role_and_label(Role::ListBoxOption, &old)
                    .is_some()
            });
            let before = contents(&folder);
            ui.get_by_role_and_label(Role::ListBoxOption, &old)
                .click_secondary();
            settle(ui);
            ui.get_by_role_and_label(Role::MenuItem, "Rename\u{2026}")
                .click();
            settle(ui);
            let typed = format!("Scrape {frames}");
            press_with(ui, Modifiers::COMMAND, Key::A);
            ui.event(Event::Text(typed.clone()));
            settle(ui);
            let at = row(ui, other);
            click_for(ui, at, frames);
            let path = task_path(&folder, own);
            wait_until(ui, |_| {
                std::fs::read_to_string(&path).unwrap().contains(&typed)
            });
            assert_only(&path, &before, &folder);
            old = typed;
        }
    }
}

/// The Calendar page on two events, both with the notes `Same.`.
fn events() -> Option<Scene> {
    let mut scene = scenes::build("calendar-page")?;
    let ui = &mut scene.harness;
    let dentist = scene.folder.join("Events/Dentist.md");
    let file = std::fs::read_to_string(&dentist).unwrap() + "Same.\n";
    let lunch = file
        .replace("vwxyz0d", "vwxyz0h")
        .replace("T14:00", "T17:00")
        .replace("T15:00", "T18:00");
    std::fs::write(&dentist, file).unwrap();
    std::fs::write(scene.folder.join("Events/Lunch.md"), lunch).unwrap();
    wait_until(ui, |ui| ui.query_all_by_label(LUNCH).next().is_some());
    Some(scene)
}

const DENTIST: &str = "Dentist, 10:00 AM–11:00 AM";
const LUNCH: &str = "Lunch, 1:00 PM–2:00 PM";

fn entry(ui: &Ui, label: &str) -> Pos2 {
    ui.query_all_by_label(label).next().unwrap().rect().center()
}

/// Open the popover of the event `label` shows, named `name`.
fn open_event(ui: &mut Ui, label: &str, name: &str) {
    if ui.query_by_role_and_label(Role::Dialog, name).is_none() {
        let at = entry(ui, label);
        click_for(ui, at, 3);
    }
    wait_until(ui, |ui| {
        ui.query_by_role_and_label(Role::Dialog, name).is_some()
    });
}

#[test]
fn notes_you_leave_for_another_event_stay_in_the_one_you_typed_them_in() {
    let Some(mut scene) = events() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    for ((own, own_name), (other, other_name)) in [
        ((DENTIST, "Dentist"), (LUNCH, "Lunch")),
        ((LUNCH, "Lunch"), (DENTIST, "Dentist")),
    ] {
        for frames in FRAMES {
            let typed = format!("Notes of {own_name}, {frames}");
            open_event(ui, own, own_name);
            let before = contents(&folder);
            type_over(ui, "Notes", &typed);
            let at = entry(ui, other);
            click_for(ui, at, frames);
            let path = folder.join(format!("Events/{own_name}.md"));
            wait_until(ui, |_| {
                std::fs::read_to_string(&path).unwrap().contains(&typed)
            });
            assert_only(&path, &before, &folder);

            // The other one shows its own notes, and closing it saves none.
            open_event(ui, other, other_name);
            assert_eq!(held(ui, "Notes").as_deref(), Some("Same.\n"), "{typed}");
            let saved = contents(&folder);
            field(ui, "Notes").click();
            settle(ui);
            let at = entry(ui, own);
            click_for(ui, at, frames);
            assert!(contents(&folder) == saved, "{typed}");

            // Undo in the first one brings back what it held.
            open_event(ui, own, own_name);
            field(ui, "Notes").click();
            settle(ui);
            press_with(ui, Modifiers::COMMAND, Key::Z);
            assert_eq!(held(ui, "Notes").as_deref(), Some("Same.\n"), "{typed}");
            let at = entry(ui, other);
            click_for(ui, at, frames);
            wait_until(ui, |_| {
                !std::fs::read_to_string(&path).unwrap().contains(&typed)
            });
            assert_only(&path, &saved, &folder);
        }
    }
}

#[test]
fn an_event_s_title_you_leave_for_another_event_renames_the_one_you_typed_it_in() {
    let Some(mut scene) = events() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let mut names = ["Dentist".to_owned(), "Lunch".to_owned()];
    let times = ["10:00 AM–11:00 AM", "1:00 PM–2:00 PM"];
    let label = |name: &str, index: usize| format!("{name}, {}", times[index]);
    for own in [0, 1] {
        for frames in FRAMES {
            let other = names[1 - own].clone();
            open_event(ui, &label(&names[own], own), &names[own].clone());
            let kept = std::fs::read(folder.join(format!("Events/{other}.md"))).unwrap();
            let typed = format!("Renamed {own} {frames}");
            type_over(ui, "Title", &typed);
            let at = entry(ui, &label(&other, 1 - own));
            click_for(ui, at, frames);
            let old = std::mem::replace(&mut names[own], typed.clone());
            let path = |name: &str| folder.join(format!("Events/{name}.md"));
            wait_until(ui, |_| path(&typed).exists());
            assert!(!path(&old).exists(), "{typed}");
            assert!(
                std::fs::read(path(&other)).unwrap() == kept,
                "{typed}: {other} changed"
            );
            wait_until(ui, |ui| {
                ui.query_all_by_label(&label(&typed, own)).next().is_some()
            });
        }
    }
}

/// Another window on the workspace selects `object` on the plugin page `page`,
/// which this window shows too.
fn select_elsewhere(ui: &mut Ui, page: &str, object: &str) {
    fn find(node: &ViewNode, object: &str) -> Option<Target> {
        node.children.iter().find_map(|child| {
            if child.id.starts_with(object) {
                let (node, item) = (node.id.clone(), child.id.clone());
                return Some(Target { node, item });
            }
            find(child, object)
        })
    }
    let frame = ui.state().app().plugin_frame();
    let view = frame.page(page).unwrap().as_ref().unwrap();
    let target = find(view.root(), object).unwrap();
    let place = PluginPlace::Page(page.to_owned());
    let app = ui.state_mut().app_mut();
    app.send_plugin_event(&place, &PluginEvent::Selected(target));
}

/// A field whose node ID names no object sends nothing when its plugin takes
/// it away: the plugin would give the text to the plot it shows by then.
#[test]
fn text_a_plugin_takes_away_goes_nowhere_without_its_object_s_id() {
    let Some(built) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = kit::opened(&built);
    let ui = &mut opened.harness;
    kit::open_page(ui, "Details");
    // Beta has no Body while Alpha's place is this.
    type_over(ui, "Place", "Alone");
    press(ui, Key::Tab);
    type_over(ui, "Body", "Typed.");
    select_elsewhere(ui, "plugin:kit:details", "Beta");
    wait_until(ui, |ui| held(ui, "Body").is_none());
    for says in [
        "Alpha: \"Alpha\" \"Alone\" \"Same.\"",
        "Beta: \"Beta\" \"\" \"Same.\"",
    ] {
        assert!(
            ui.query_all_by_label_contains(says).next().is_some(),
            "{says}"
        );
    }
    // It waits in Alpha's field.
    select_elsewhere(ui, "plugin:kit:details", "Alpha");
    wait_until(ui, |ui| held(ui, "Body").is_some());
    assert_eq!(held(ui, "Body").as_deref(), Some("Typed."));
}

/// What you're typing goes to its own task when another window selects
/// another one, which takes the field away without a click here.
#[test]
fn text_you_still_type_goes_to_its_task_when_another_window_selects_another() {
    for body in ["Same.\n", "Other.\n"] {
        for (label, typed) in [("Description", "Typed."), ("Title", "Renamed")] {
            let Some(mut scene) = tasks(body) else {
                return;
            };
            let (ui, folder) = (&mut scene.harness, scene.folder.clone());
            select_task(ui, OWN);
            let before = contents(&folder);
            type_over(ui, label, typed);
            select_elsewhere(ui, TASKS_PAGE, OTHER_ID);
            wait_until(ui, |ui| held(ui, "Title").as_deref() == Some(OTHER));
            let own = task_path(&folder, OWN);
            if label == "Title" {
                let renamed = task_path(&folder, typed);
                wait_until(ui, |_| renamed.exists());
                assert_eq!(std::fs::read(&renamed).unwrap(), before[&own]);
                assert!(!own.exists());
            } else {
                wait_until(ui, |_| {
                    std::fs::read_to_string(&own).unwrap().contains(typed)
                });
                assert_only(&own, &before, &folder);
            }
            let other = task_path(&folder, OTHER);
            assert_eq!(std::fs::read(&other).unwrap(), before[&other], "{label}");
        }
    }
}

/// Another window took the field away and another app wrote the task before
/// this one saw it: the other app's text stays, and a notice says so.
#[test]
fn text_you_still_type_never_overwrites_a_task_that_another_app_wrote() {
    // Noura may see the other app's change before the plugin gets your text.
    for (deletes, seen) in [(false, false), (false, true), (true, false), (true, true)] {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        select_task(ui, OWN);
        let other = std::fs::read(task_path(&folder, OTHER)).unwrap();
        type_over(ui, "Description", "Typed.");
        select_elsewhere(ui, TASKS_PAGE, OTHER_ID);
        let shows_other = |ui: &Ui| {
            let frame = ui.state().app().plugin_frame();
            let view = frame.page(TASKS_PAGE).unwrap().as_ref().unwrap();
            format!("{:?}", view.root()).contains(&format!("description:{OTHER_ID}"))
        };
        // The plugin drew the other task, and this window hasn't yet.
        let start = Instant::now();
        while !shows_other(ui) {
            assert!(start.elapsed() < 10 * LIMIT, "it never drew");
            ui.state_mut().app_mut().poll();
            std::thread::sleep(Duration::from_millis(1));
        }
        let own = task_path(&folder, OWN);
        let app = ui.state().app();
        app.pause_plugin_for_testing(TASKS_PAGE, true);
        ui.run_steps(3);
        let theirs = files::task("b", "status: todo\n", "Theirs.\n");
        if deletes {
            std::fs::remove_file(&own).unwrap();
        } else {
            std::fs::write(&own, &theirs).unwrap();
        }
        let wrote = Instant::now();
        while seen && wrote.elapsed() < Duration::from_secs(1) {
            ui.step();
            std::thread::sleep(Duration::from_millis(10));
        }
        let app = ui.state().app();
        app.pause_plugin_for_testing(TASKS_PAGE, false);
        kit::not_saved(ui);
        assert_eq!(
            std::fs::read_to_string(&own).ok(),
            (!deletes).then_some(theirs)
        );
        assert_eq!(std::fs::read(task_path(&folder, OTHER)).unwrap(), other);
    }
}

/// The same for an event whose popover another window takes away.
#[test]
fn notes_you_still_type_go_to_their_event_when_another_window_opens_another() {
    let Some(mut scene) = events() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    open_event(ui, DENTIST, "Dentist");
    let before = contents(&folder);
    type_over(ui, "Notes", "Typed.");
    select_elsewhere(
        ui,
        "plugin:calendar:calendar",
        "event_01jbcdefghjkmnpqrstvwxyz0h",
    );
    wait_until(ui, |ui| held(ui, "Title").as_deref() == Some("Lunch"));
    let own = folder.join("Events/Dentist.md");
    wait_until(ui, |_| {
        std::fs::read_to_string(&own).unwrap().contains("Typed.")
    });
    assert_only(&own, &before, &folder);
    assert_eq!(held(ui, "Notes").as_deref(), Some("Same.\n"));
}

/// Text a task couldn't save stays in its field while the task shows, also
/// after you did something else to it, and saves once you try again.
#[test]
fn text_a_task_couldnt_save_stays_in_the_field_for_you_to_try_again() {
    for (label, typed) in [("Description", "Typed."), ("Title", "Renamed")] {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        select_task(ui, OWN);
        let before = contents(&folder);
        type_over(ui, label, typed);
        read_only(&folder.join("tasks"), true);
        // The click that leaves the field opens the menu.
        ui.get_by_role_and_label(Role::Button, "Priority").click();
        settle(ui);
        ui.get_by_role_and_label(Role::MenuItemRadio, "High")
            .click();
        settle(ui);
        wait_until(ui, |ui| {
            let mut says = ui.query_all_by_label_contains("Couldn't change the task");
            says.next().is_some()
        });
        assert_eq!(held(ui, label).as_deref(), Some(typed));
        read_only(&folder.join("tasks"), false);
        assert!(contents(&folder) == before, "{label}");

        field(ui, label).click();
        settle(ui);
        press(ui, Key::Tab);
        let name = if label == "Title" { typed } else { OWN };
        let path = task_path(&folder, name);
        wait_until(ui, |_| {
            std::fs::read_to_string(&path)
                .is_ok_and(|text| label == "Title" || text.contains(typed))
        });
        assert_eq!(held(ui, label).as_deref(), Some(typed));
    }
}

/// The same for an event whose popover stays open.
#[test]
fn text_an_event_couldnt_save_stays_in_the_field_for_you_to_try_again() {
    for (label, typed) in [("Notes", "Typed."), ("Title", "Renamed")] {
        let Some(mut scene) = events() else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        open_event(ui, DENTIST, "Dentist");
        let before = contents(&folder);
        type_over(ui, label, typed);
        read_only(&folder.join("Events"), true);
        ui.get_by_role_and_label(Role::CheckBox, "All day").click();
        settle(ui);
        wait_until(ui, |ui| ui.query_by_label(NOT_SAVED).is_some());
        assert_eq!(held(ui, label).as_deref(), Some(typed));
        read_only(&folder.join("Events"), false);
        assert!(contents(&folder) == before, "{label}");

        field(ui, label).click();
        settle(ui);
        press(ui, Key::Tab);
        let name = if label == "Title" { typed } else { "Dentist" };
        let path = folder.join(format!("Events/{name}.md"));
        wait_until(ui, |_| {
            std::fs::read_to_string(&path)
                .is_ok_and(|text| label == "Title" || text.contains(typed))
        });
        assert_eq!(held(ui, label).as_deref(), Some(typed));
    }
}

/// A copy of an event's file has the event's ID too, so nothing you change in
/// the event saves until the copy is gone.
#[test]
fn text_an_event_with_a_copy_couldnt_save_stays_in_the_field() {
    for (label, typed) in [("Notes", "Typed."), ("Title", "Renamed")] {
        let Some(mut scene) = events() else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        let file = folder.join("Events/Dentist.md");
        let copy = folder.join("Events/Dentist copy.md");
        open_event(ui, DENTIST, "Dentist");
        type_over(ui, label, typed);
        std::fs::copy(&file, &copy).unwrap();
        // Until Noura sees the copy, the event still saves.
        wait_until(ui, |ui| {
            let mut entries = ui.query_all_by_label_contains("Dentist copy, ");
            entries.next().is_some()
        });
        let before = contents(&folder);
        ui.get_by_role_and_label(Role::CheckBox, "All day").click();
        settle(ui);
        wait_until(ui, |ui| {
            let mut says = ui.query_all_by_label_contains("Another file has the event's ID.");
            says.next().is_some()
        });
        assert_eq!(held(ui, label).as_deref(), Some(typed));
        assert!(contents(&folder) == before, "{label}");

        // Noura has to see that the copy is gone first.
        std::fs::remove_file(&copy).unwrap();
        let name = if label == "Title" { typed } else { "Dentist" };
        let path = folder.join(format!("Events/{name}.md"));
        let saved = || {
            std::fs::read_to_string(&path)
                .is_ok_and(|text| label == "Title" || text.contains(typed))
        };
        for _ in 0..50 {
            field(ui, label).click();
            settle(ui);
            press(ui, Key::Tab);
            settle(ui);
            if saved() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(saved(), "{label}");
        assert_eq!(held(ui, label).as_deref(), Some(typed));
    }
}

/// The same for a task: the pane can't show it while its file has a copy, and
/// the text is in the field again once the copy is gone.
#[test]
fn text_a_task_with_a_copy_couldnt_save_comes_back_with_the_task() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    select_task(ui, OWN);
    let own = task_path(&folder, OWN);
    let copy = task_path(&folder, "Copy");
    type_over(ui, "Description", "Typed.");
    std::fs::copy(&own, &copy).unwrap();
    wait_until(ui, |ui| held(ui, "Description").is_none());
    std::fs::remove_file(&copy).unwrap();
    wait_until(ui, |ui| held(ui, "Description").is_some());
    assert_eq!(held(ui, "Description").as_deref(), Some("Typed."));
    let saved = || std::fs::read_to_string(&own).unwrap().contains("Typed.");
    if !saved() {
        field(ui, "Description").click();
        settle(ui);
        press(ui, Key::Tab);
        wait_until(ui, |_| saved());
    }
}

/// A new event that couldn't save leaves nothing in the fields of a later one,
/// also once Calendar started again.
#[test]
fn a_later_new_event_starts_empty_after_one_that_couldnt_save() {
    let Some(mut scene) = events() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    read_only(&folder.join("Events"), true);
    for restart in [false, true, true] {
        ui.get_by_role_and_label(Role::Button, "New event").click();
        wait_until(ui, |ui| held(ui, "Title").as_deref() == Some("New event"));
        assert_eq!(held(ui, "Notes").as_deref(), Some(""));
        type_over(ui, "Notes", "Bring cake.");
        press(ui, Key::Tab);
        wait_until(ui, |ui| ui.query_by_label(NOT_SAVED).is_some());
        assert_eq!(held(ui, "Notes").as_deref(), Some("Bring cake."));
        press(ui, Key::Escape);
        wait_until(ui, |ui| held(ui, "Notes").is_none());
        if restart {
            for on in [false, true] {
                let app = ui.state_mut().app_mut();
                assert!(app.act_on_plugin("calendar", PluginAction::SetEnabled(on)));
                settle(ui);
            }
            ui.get_by_role_and_label(Role::Link, "Calendar").click();
            wait_until(ui, |ui| {
                ui.query_by_role_and_label(Role::Button, "New event")
                    .is_some()
            });
        }
    }
    read_only(&folder.join("Events"), false);
}

/// A new event that can't get its file keeps its title and its notes, and the
/// next new event starts empty.
#[test]
fn a_new_event_that_couldnt_save_keeps_what_you_typed() {
    let Some(mut scene) = events() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let new_event = |ui: &mut Ui| {
        ui.get_by_role_and_label(Role::Button, "New event").click();
        wait_until(ui, |ui| held(ui, "Title").as_deref() == Some("New event"));
    };
    new_event(ui);
    read_only(&folder.join("Events"), true);
    type_over(ui, "Title", "Party");
    press(ui, Key::Tab);
    wait_until(ui, |ui| ui.query_by_label(NOT_SAVED).is_some());
    type_over(ui, "Notes", "Bring cake.");
    ui.get_by_role_and_label(Role::CheckBox, "All day").click();
    settle(ui);
    assert_eq!(held(ui, "Title").as_deref(), Some("Party"));
    assert_eq!(held(ui, "Notes").as_deref(), Some("Bring cake."));
    read_only(&folder.join("Events"), false);

    for label in ["Title", "Notes"] {
        field(ui, label).click();
        settle(ui);
        press(ui, Key::Tab);
    }
    let path = folder.join("Events/Party.md");
    wait_until(ui, |_| {
        std::fs::read_to_string(&path).is_ok_and(|text| text.contains("Bring cake."))
    });
    press(ui, Key::Escape);
    new_event(ui);
    assert_eq!(held(ui, "Notes").as_deref(), Some(""));
}

/// What an open event says when Noura couldn't write its file.
const NOT_SAVED: &str = "Noura couldn't save the event. Try again.";

/// A plugin whose fields have the same node IDs for every object, so the
/// text goes to the one selected when the plugin hears of it.
#[test]
fn a_plugin_whose_fields_dont_name_their_object_gets_the_text_first_and_once() {
    text_goes_first_and_once(["Alpha", "Beta"]);
}

/// The same with a click in the sidebar, which the window draws before the
/// page.
#[test]
fn a_click_in_the_sidebar_comes_after_the_text_you_typed_on_the_page() {
    text_goes_first_and_once(["Alpha in the sidebar", "Beta in the sidebar"]);
}

/// Type in each field of the kit plugin's Details page and click the other
/// plot, whose rows are `rows`.
fn text_goes_first_and_once(rows: [&str; 2]) {
    let Some(built) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = kit::opened(&built);
    let ui = &mut opened.harness;
    kit::open_page(ui, "Details");
    let holds = |ui: &Ui, name: &str| {
        ui.query_all_by_label_contains(&format!("{name}: "))
            .find_map(|text| text.value().or_else(|| text.accesskit_node().label()))
            .unwrap()
    };
    let mut plots =
        [["Alpha", "", "Same."], ["Beta", "", "Same."]].map(|plot| plot.map(str::to_owned));
    let said = |name: &str, [title, place, body]: &[String; 3]| {
        format!("{name}: {title:?} {place:?} {body:?}")
    };
    let names = ["Alpha", "Beta"];
    let at = |ui: &Ui, plot: usize| {
        ui.get_by_role_and_label(Role::ListBoxOption, rows[plot])
            .rect()
            .center()
    };
    for (index, label) in ["Title", "Place", "Body"].into_iter().enumerate() {
        for own in [0, 1] {
            for frames in FRAMES {
                let row = at(ui, own);
                click_for(ui, row, 3);
                let typed = format!("{label} {own} {frames}");
                type_over(ui, label, &typed);
                let row = at(ui, 1 - own);
                click_for(ui, row, frames);
                let old = std::mem::replace(&mut plots[own][index], typed.clone());
                for (name, plot) in names.iter().zip(&plots) {
                    assert_eq!(holds(ui, name), said(name, plot), "{typed}");
                }
                assert_eq!(held(ui, label).as_ref(), Some(&plots[1 - own][index]));
                // Undo in the other one's field takes nothing over, and
                // leaving it sends nothing.
                field(ui, label).click();
                settle(ui);
                press_with(ui, Modifiers::COMMAND, Key::Z);
                let row = at(ui, own);
                click_for(ui, row, frames);
                for (name, plot) in names.iter().zip(&plots) {
                    assert_eq!(holds(ui, name), said(name, plot), "{typed}, then undo");
                }
                // Both hold the same again.
                type_over(ui, label, &old);
                press(ui, Key::Tab);
                plots[own][index] = old;
            }
        }
    }
}

/// The same with a plugin that hears of the text and of the click only once
/// it's done with something else.
#[test]
fn a_slow_plugin_whose_fields_dont_name_their_object_keeps_the_text_apart() {
    let Some(built) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = kit::opened(&built);
    let ui = &mut opened.harness;
    kit::open_page(ui, "Details");
    let page = "plugin:kit:details";
    for frames in FRAMES {
        let at = ui
            .get_by_role_and_label(Role::ListBoxOption, "Alpha")
            .rect()
            .center();
        click_for(ui, at, 3);
        let typed = format!("Typed {frames}");
        type_over(ui, "Body", &typed);
        let at = ui
            .get_by_role_and_label(Role::ListBoxOption, "Beta")
            .rect()
            .center();
        ui.state_mut()
            .app_mut()
            .pause_plugin_for_testing(page, true);
        click_without_waiting(ui, at, frames);
        // Your text stays until the plugin answers.
        assert_eq!(held(ui, "Body").as_ref(), Some(&typed));
        ui.state_mut()
            .app_mut()
            .pause_plugin_for_testing(page, false);
        settle(ui);
        ui.get_by_label(&format!("Alpha: \"Alpha\" \"\" {typed:?}"));
        ui.get_by_label("Beta: \"Beta\" \"\" \"Same.\"");
        assert_eq!(held(ui, "Body").as_deref(), Some("Same."));
    }
}

/// Right-click `own` in the list `list`, choose the menu item `rename`, type
/// `typed` in the field `label` and click `other`.
fn rename_and_click(
    ui: &mut Ui,
    (list, own, other): (&str, &str, &str),
    (rename, label): (&str, &str),
    (typed, frames): (&str, usize),
) {
    wait_until(ui, |ui| {
        ui.query_by_role_and_label(Role::ListBox, list)
            .is_some_and(|list| {
                [own, other].iter().all(|name| {
                    list.query_by_role_and_label(Role::ListBoxOption, name)
                        .is_some()
                })
            })
    });
    ui.get_by_role_and_label(Role::ListBox, list)
        .get_by_role_and_label(Role::ListBoxOption, own)
        .click_secondary();
    settle(ui);
    ui.get_by_role_and_label(Role::MenuItem, rename).click();
    wait_until(ui, |ui| held(ui, label).is_some());
    type_over(ui, label, typed);
    let at = ui
        .get_by_role_and_label(Role::ListBox, list)
        .get_by_role_and_label(Role::ListBoxOption, other)
        .rect()
        .center();
    click_for(ui, at, frames);
}

/// The names of the files under `folder` that hold `id`.
fn named(folder: &Path, id: &str) -> Vec<String> {
    contents(folder)
        .into_iter()
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains(&format!("\nid: {id}\n")))
        .map(|(path, _)| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_task_renamed_in_its_row_keeps_the_name_when_you_click_another() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let mut names = [OWN.to_owned(), OTHER.to_owned()];
    for own in [0, 1] {
        for frames in FRAMES {
            let typed = format!("Renamed {own} {frames}");
            let other = names[1 - own].clone();
            let row = ("No date", names[own].as_str(), other.as_str());
            let field = ("Rename\u{2026}", "Task name");
            rename_and_click(ui, row, field, (&typed, frames));
            let path = task_path(&folder, &typed);
            wait_until(ui, |_| path.exists());
            assert!(!task_path(&folder, &names[own]).exists());
            assert!(task_path(&folder, &other).exists());
            names[own] = typed;
        }
    }
}

/// The Projects page on Garden and Yard.
fn projects() -> Option<Scene> {
    let mut scene = scenes::build("projects-board")?;
    let file = files::project("k", "Same.\n");
    let yard = scene.folder.join("projects/Yard/Yard.md");
    std::fs::create_dir_all(yard.parent().unwrap()).unwrap();
    std::fs::write(yard, file).unwrap();
    wait_until(&mut scene.harness, |ui| {
        ui.query_by_role_and_label(Role::ListBoxOption, "Yard")
            .is_some()
    });
    Some(scene)
}

#[test]
fn a_new_task_goes_to_the_project_you_named_it_in_when_you_click_another() {
    let Some(mut scene) = projects() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    for (own, other) in [("Garden", "Yard"), ("Yard", "Garden")] {
        for frames in FRAMES {
            let at = |ui: &Ui, name: &str| {
                ui.get_by_role_and_label(Role::ListBox, "Projects")
                    .get_by_role_and_label(Role::ListBoxOption, name)
                    .rect()
                    .center()
            };
            let row = at(ui, own);
            click_for(ui, row, 3);
            ui.get_by_role_and_label(Role::Button, "Add task").click();
            wait_until(ui, |ui| held(ui, "New task name").is_some());
            let typed = format!("Task of {own} {frames}");
            ui.event(Event::Text(typed.clone()));
            settle(ui);
            let row = at(ui, other);
            click_for(ui, row, frames);
            let made = || {
                contents(&folder)
                    .into_iter()
                    .find(|(path, _)| path.ends_with(format!("{typed}.md")))
                    .map(|(_, bytes)| String::from_utf8(bytes).unwrap())
            };
            wait_until(ui, |_| made().is_some());
            let file = made().unwrap();
            assert!(file.contains(&format!("[[{own}]]")), "{file}");
        }
    }
}

#[test]
fn a_project_s_new_name_stays_its_own_when_you_click_another() {
    let Some(mut scene) = projects() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let ids = ["h", "k"].map(|id| format!("project_01jbcdefghjkmnpqrstvwxyz0{id}"));
    let mut names = ["Garden".to_owned(), "Yard".to_owned()];
    for own in [0, 1] {
        for frames in FRAMES {
            let typed = format!("Renamed {own} {frames}");
            let other = names[1 - own].clone();
            let row = ("Projects", names[own].as_str(), other.as_str());
            rename_and_click(ui, row, ("Rename", "Project name"), (&typed, frames));
            names[own] = typed;
            for (id, name) in ids.iter().zip(&names) {
                wait_until(ui, |_| named(&folder, id) == [name.clone()]);
            }
        }
    }
}

#[test]
fn a_calendar_s_new_name_stays_its_own_when_you_click_another() {
    let Some(mut scene) = events() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let mut names = ["Home".to_owned(), "Work".to_owned()];
    let bytes = |name: &str| std::fs::read(folder.join(format!("Calendars/{name}.md"))).ok();
    for own in [0, 1] {
        for frames in FRAMES {
            let typed = format!("Renamed {own} {frames}");
            let other = names[1 - own].clone();
            let kept = bytes(&other);
            let row = ("Calendars", names[own].as_str(), other.as_str());
            rename_and_click(ui, row, ("Rename", "Calendar name"), (&typed, frames));
            wait_until(ui, |_| bytes(&typed).is_some());
            assert!(bytes(&names[own]).is_none(), "{typed}");
            assert!(bytes(&other) == kept, "{typed}");
            names[own] = typed;
        }
    }
}

/// However you leave a description, your text is saved in its own task,
/// unless you took it back or another app changed that task meanwhile. The
/// other task keeps its own, and its field shows it.
#[test]
fn every_way_out_of_a_field_saves_the_text_in_its_own_task() {
    type Leave = fn(&mut Ui, &Path);
    fn key(ui: &mut Ui, modifiers: Modifiers, key: Key) {
        press_with(ui, modifiers, key);
    }
    fn button(ui: &mut Ui, name: &str) {
        ui.get_by_role_and_label(Role::Button, name).click();
        settle(ui);
    }
    let ways: [(&str, bool, Leave); 17] = [
        ("Tab", true, |ui, _| key(ui, Modifiers::NONE, Key::Tab)),
        ("Shift+Tab", true, |ui, _| {
            key(ui, Modifiers::SHIFT, Key::Tab);
        }),
        ("New task", true, |ui, _| button(ui, "New task")),
        ("New tab", true, |ui, _| button(ui, "New tab")),
        ("New tab by key", true, |ui, _| {
            key(ui, Modifiers::COMMAND, Key::T);
        }),
        ("Close tab", true, |ui, _| {
            key(ui, Modifiers::COMMAND, Key::W);
        }),
        ("Back", true, |ui, _| {
            key(ui, Modifiers::COMMAND, Key::OpenBracket);
        }),
        ("Another page", true, |ui, _| {
            ui.get_by_role_and_label(Role::Link, "Files").click();
            settle(ui);
        }),
        ("The other task's file", true, |ui, _| {
            let path = format!("tasks/{OTHER}.md");
            let app = ui.state_mut().app_mut();
            app.open_file(&path, OpenAs::Preview);
            settle(ui);
        }),
        ("The plugin turned off and on", true, |ui, _| {
            let app = ui.state_mut().app_mut();
            assert!(app.act_on_plugin("tasks", PluginAction::SetEnabled(false)));
            settle(ui);
            let app = ui.state_mut().app_mut();
            assert!(app.act_on_plugin("tasks", PluginAction::SetEnabled(true)));
            wait_until(ui, |ui| {
                let app = ui.state().app();
                app.all_pages().iter().any(|page| page.id == TASKS_PAGE)
            });
        }),
        ("Save, then the other task", true, |ui, _| {
            key(ui, Modifiers::COMMAND, Key::S);
            let at = row(ui, OTHER);
            click_for(ui, at, 1);
        }),
        ("Command+Return, then the other task", true, |ui, _| {
            key(ui, Modifiers::COMMAND, Key::Enter);
            let at = row(ui, OTHER);
            click_for(ui, at, 1);
        }),
        ("Close window", true, |ui, _| ui.state_mut().close_window()),
        ("Quit", true, |ui, _| {
            ui.state_mut().app_mut().request_quit();
        }),
        ("Escape", false, |ui, _| {
            key(ui, Modifiers::NONE, Key::Escape);
        }),
        ("Undo", false, |ui, _| {
            key(ui, Modifiers::COMMAND, Key::Z);
        }),
        ("Another app deletes it", false, |ui, folder| {
            std::fs::remove_file(task_path(folder, OWN)).unwrap();
            wait_until(ui, |ui| held(ui, "Description").is_none());
        }),
    ];
    for (way, saves, leave) in ways {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        select_task(ui, OWN);
        let before = contents(&folder);
        type_over(ui, "Description", "Typed.");
        leave(ui, &folder);
        println!("left by {way}");
        let own = task_path(&folder, OWN);
        let goes = ["Close window", "Quit"].contains(&way);
        if goes {
            // The text is on disk by the time the window goes.
            let start = Instant::now();
            while !ui.state().is_closed() && !ui.state().is_quitting() {
                assert!(start.elapsed() < 10 * LIMIT, "{way} never went");
                ui.step();
            }
            let holds = std::fs::read_to_string(&own).unwrap();
            assert!(holds.contains("Typed."), "{way}");
        } else if saves {
            wait_until(ui, |_| {
                std::fs::read_to_string(&own).unwrap().contains("Typed.")
            });
        } else {
            let holds = std::fs::read_to_string(&own).unwrap_or_default();
            assert!(!holds.contains("Typed."), "{way}");
        }
        assert_only(&own, &before, &folder);
        if goes {
            continue;
        }

        // Back on the page, the other one's field holds its own text, and
        // leaving it saves none.
        let app = ui.state_mut().app_mut();
        app.open_page(TASKS_PAGE, OpenAs::Kept);
        settle(ui);
        // A plugin that started again shows its first list.
        ui.get_by_role_and_label(Role::ListBox, "Views")
            .get_by_role_and_label(Role::ListBoxOption, "All")
            .click();
        settle(ui);
        select_task(ui, OTHER);
        assert_eq!(held(ui, "Description").as_deref(), Some("Same."), "{way}");
        let saved = contents(&folder);
        field(ui, "Description").click();
        settle(ui);
        press(ui, Key::Tab);
        assert!(contents(&folder) == saved, "{way}");
        if saves {
            select_task(ui, OWN);
            let shows = held(ui, "Description");
            assert_eq!(shows.as_deref(), Some("Typed."), "{way}");
        }
    }
}

/// Whether the Tasks page, as its plugin drew it last, holds `text`.
fn drew(ui: &Ui, text: &str) -> bool {
    let frame = ui.state().app().plugin_frame();
    let view = frame.page(TASKS_PAGE).unwrap().as_ref().unwrap();
    format!("{:?}", view.root()).contains(text)
}

/// Another app writes the task while you type in it: your text stays in the
/// field until you leave it. Then theirs stays in the file and shows, and the
/// notice holds yours. A field you typed nothing in shows theirs at once.
#[test]
fn what_you_type_stays_in_its_field_when_another_app_changes_the_task() {
    for typed in [true, false] {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        select_task(ui, OWN);
        if typed {
            type_over(ui, "Description", "Typed.");
        } else {
            field(ui, "Description").click();
            settle(ui);
        }
        let own = task_path(&folder, OWN);
        let theirs = files::task("b", "status: todo\n", "Theirs.\n");
        std::fs::write(&own, &theirs).unwrap();
        wait_until(ui, |ui| drew(ui, "Theirs."));
        settle(ui);
        if !typed {
            assert_eq!(held(ui, "Description").as_deref(), Some("Theirs."));
            continue;
        }
        assert_eq!(held(ui, "Description").as_deref(), Some("Typed."));
        ui.event(Event::Text(" On.".to_owned()));
        settle(ui);
        assert_eq!(held(ui, "Description").as_deref(), Some("Typed. On."));
        press(ui, Key::Tab);
        wait_until(ui, |ui| ui.state().app().notice_text().is_some());
        assert_eq!(ui.state().app().notice_text(), Some("Typed. On."));
        kit::not_saved(ui);
        assert_eq!(std::fs::read_to_string(&own).unwrap(), theirs);
        assert_eq!(held(ui, "Description").as_deref(), Some("Theirs."));
    }
}

/// You type in the same field in two windows and leave the other one first:
/// this one's text is older, so the other's stays in the file and shows, and
/// the notice holds this one's. What you type here next goes over it.
#[test]
fn text_you_typed_earlier_never_replaces_another_windows() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    select_task(ui, OWN);
    type_over(ui, "Description", "Older.");
    let mut second = ui.state_mut().app_mut().new_window().unwrap();
    let place = PluginPlace::Page(TASKS_PAGE.to_owned());
    let typed = |text: &str| {
        PluginEvent::Changed(app_core::Field {
            node: format!("selected-description:{OWN_ID}"),
            value: app_core::InputValue::Multiline(text.to_owned()),
        })
    };
    let own = task_path(&folder, OWN);
    let holds = |text: &str| std::fs::read_to_string(&own).unwrap().contains(text);
    second.send_plugin_text(&place, &typed("Newer."), Some("Same."));
    wait_until(ui, |ui| holds("Newer.") && drew(ui, "Newer."));
    settle(ui);
    assert_eq!(held(ui, "Description").as_deref(), Some("Older."));

    press(ui, Key::Tab);
    wait_until(ui, |ui| {
        ui.state().app().notice().is_some() || !holds("Newer.")
    });
    assert!(holds("Newer."));
    assert_eq!(ui.state().app().notice_text(), Some("Older."));
    kit::not_saved(ui);
    assert_eq!(held(ui, "Description").as_deref(), Some("Newer."));

    type_over(ui, "Description", "Newest.");
    press(ui, Key::Tab);
    wait_until(ui, |_| holds("Newest."));
}

/// You leave a field, come back and type again before the plugin answered:
/// it saves both texts, one after the other.
#[test]
fn text_you_type_before_the_last_one_is_saved_stays() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    select_task(ui, OWN);
    type_over(ui, "Description", "First.");
    ui.state().app().pause_plugin_for_testing(TASKS_PAGE, true);
    ui.key_press(Key::Tab);
    ui.run_steps(3);
    ui.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    ui.run_steps(3);
    ui.key_press_modifiers(Modifiers::COMMAND, Key::A);
    ui.event(Event::Text("Second.".to_owned()));
    ui.run_steps(3);
    ui.state().app().pause_plugin_for_testing(TASKS_PAGE, false);
    let own = task_path(&folder, OWN);
    let holds = |text: &str| std::fs::read_to_string(&own).unwrap().contains(text);
    wait_until(ui, |ui| holds("First.") && drew(ui, "First."));
    settle(ui);
    assert_eq!(held(ui, "Description").as_deref(), Some("Second."));
    press(ui, Key::Tab);
    wait_until(ui, |_| holds("Second."));
    settle(ui);
    assert!(ui.state().app().notice().is_none());
}

/// The same as above for a name you type in a task's row.
#[test]
fn a_name_you_type_stays_in_its_field_when_another_app_renames_the_task() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    ui.get_by_role_and_label(Role::ListBoxOption, OWN)
        .click_secondary();
    settle(ui);
    ui.get_by_role_and_label(Role::MenuItem, "Rename\u{2026}")
        .click();
    wait_until(ui, |ui| held(ui, "Task name").is_some());
    type_over(ui, "Task name", "Mine");
    std::fs::rename(task_path(&folder, OWN), task_path(&folder, "Theirs")).unwrap();
    wait_until(ui, |ui| drew(ui, "\"Theirs\""));
    settle(ui);
    assert_eq!(held(ui, "Task name").as_deref(), Some("Mine"));
    press(ui, Key::Enter);
    wait_until(ui, |ui| ui.state().app().notice_text().is_some());
    assert_eq!(ui.state().app().notice_text(), Some("Mine"));
    assert!(task_path(&folder, "Theirs").exists());
    assert!(!task_path(&folder, "Mine").exists());
}

/// Another window turns the plugin off while you type in this one: your text
/// is saved first. When the plugin doesn't take it in time, this window says
/// so and offers the text to copy.
#[test]
fn text_you_still_type_is_saved_before_another_window_turns_the_plugin_off() {
    for answers in [true, false] {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        select_task(ui, OWN);
        type_over(ui, "Description", "Typed.");
        let mut second = ui.state_mut().app_mut().new_window().unwrap();
        if !answers {
            ui.state().app().pause_plugin_for_testing(TASKS_PAGE, true);
        }
        assert!(second.act_on_plugin("tasks", PluginAction::SetEnabled(false)));
        let own = std::fs::read_to_string(task_path(&folder, OWN)).unwrap();
        assert_eq!(own.contains("Typed."), answers);
        ui.run_steps(10);
        let notice = ui.state().app().notice().map(|notice| notice.title.clone());
        assert_eq!(notice.is_none(), answers, "{notice:?}");
        let copies = (!answers).then_some("Typed.");
        assert_eq!(ui.state().app().notice_text(), copies);
        assert!(second.notice().is_none());
    }
}

/// Another app wrote the task just before you close the window or quit: the
/// window stays once, with your text to copy, and goes when you ask again.
/// The system ending Noura doesn't wait for you.
#[test]
fn a_window_stays_once_when_what_you_typed_wasnt_saved() {
    for (way, _, went) in GOES.iter().filter(|(way, ..)| *way != "switch") {
        for left in [false, true] {
            let Some(mut scene) = tasks("Same.\n") else {
                return;
            };
            let (ui, folder) = (&mut scene.harness, scene.folder.clone());
            select_task(ui, OWN);
            type_over(ui, "Description", "Typed.");
            let own = task_path(&folder, OWN);
            let theirs = files::task("b", "status: todo\n", "Theirs.\n");
            std::fs::write(&own, &theirs).unwrap();
            if left {
                // The plugin has not answered yet when you close.
                if *way != "end" {
                    ui.state().app().pause_plugin_for_testing(TASKS_PAGE, true);
                }
                ui.key_press(Key::Tab);
                ui.step();
            }
            let go = |ui: &mut Ui| match *way {
                "close" => ui.state_mut().close_window(),
                "quit" => ui.state_mut().app_mut().request_quit(),
                _ => {
                    ui.state_mut().save_before_exit();
                }
            };
            go(ui);
            if left && *way != "end" {
                ui.state().app().pause_plugin_for_testing(TASKS_PAGE, false);
            }
            let start = Instant::now();
            while !went(ui) && ui.state().app().notice_text().is_none() {
                assert!(start.elapsed() < 10 * LIMIT, "{way} did nothing");
                ui.step();
            }
            assert_eq!(std::fs::read_to_string(&own).unwrap(), theirs);
            if *way == "end" {
                continue;
            }
            assert!(!went(ui), "{way}");
            assert_eq!(ui.state().app().notice_text(), Some("Typed."), "{way}");
            settle(ui);
            assert!(!went(ui), "{way}");
            go(ui);
            let start = Instant::now();
            while !went(ui) {
                assert!(start.elapsed() < 10 * LIMIT, "{way} never went");
                ui.step();
            }
            assert_eq!(std::fs::read_to_string(&own).unwrap(), theirs);
        }
    }
}

/// The window stayed open once, and you typed something else in it before
/// you ask again: a plugin that works still saves that.
#[test]
fn what_you_type_after_a_window_stayed_is_saved_before_it_goes() {
    for (way, go, went) in &GOES[..2] {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        select_task(ui, OWN);
        type_over(ui, "Description", "Typed.");
        let own = task_path(&folder, OWN);
        std::fs::write(&own, files::task("b", "status: todo\n", "Theirs.\n")).unwrap();
        go(ui, &folder);
        let start = Instant::now();
        while ui.state().app().notice_text().is_none() {
            assert!(start.elapsed() < 10 * LIMIT, "{way} said nothing");
            ui.step();
        }
        settle(ui);
        type_over(ui, "Description", "Typed again.");
        assert!(ui.state().app().notice_text().is_some());
        go(ui, &folder);
        let start = Instant::now();
        while !went(ui) {
            assert!(start.elapsed() < 10 * LIMIT, "{way} never went");
            ui.step();
        }
        let saved = std::fs::read_to_string(&own).unwrap();
        assert!(saved.contains("Typed again."), "{way}: {saved}");
    }
}

/// When the system ends Noura, as at logout, no frame draws after it asks:
/// your text is on disk by the time Noura says it's ready.
#[test]
fn text_you_still_type_is_on_disk_before_the_system_ends_noura() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let ui = &mut scene.harness;
    select_task(ui, OWN);
    type_over(ui, "Description", "Typed.");
    assert!(ui.state_mut().save_before_exit());
    let own = std::fs::read_to_string(task_path(&scene.folder, OWN)).unwrap();
    assert!(own.contains("Typed."), "{own}");
}

/// A quit that another window asks for waits for what you type in this one,
/// though it shows no note.
#[test]
fn text_you_still_type_is_saved_before_another_window_quits_noura() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let ui = &mut scene.harness;
    select_task(ui, OWN);
    type_over(ui, "Description", "Typed.");
    let mut second = ui.state_mut().app_mut().new_window().unwrap();
    second.request_quit();
    let start = Instant::now();
    while !second.take_quit() {
        assert!(start.elapsed() < 10 * LIMIT, "it never quit");
        ui.step();
        second.poll();
    }
    let own = std::fs::read_to_string(task_path(&scene.folder, OWN)).unwrap();
    assert!(own.contains("Typed."), "{own}");
}

/// You type, go to another app, and the window closes, Noura quits or the
/// system ends it from there: your text is saved.
#[test]
fn text_you_still_type_is_saved_when_noura_ends_behind_another_app() {
    for goes in GOES {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, own) = (&mut scene.harness, task_path(&scene.folder, OWN));
        select_task(ui, OWN);
        type_over(ui, "Description", "Typed.");
        ui.input_mut().focused = false;
        settle(ui);
        go_with_a_name(ui, goes, "description", || {
            std::fs::read_to_string(&own).unwrap().contains("Typed.")
        });
    }
}

/// The notice's title and text to copy in `ui`.
fn unsaved(ui: &Ui) -> Option<(String, String)> {
    let app = ui.state().app();
    let title = app.notice()?.title.clone();
    Some((title, app.notice_text()?.to_owned()))
}

/// The notice that offers to copy `text`.
fn offers(text: &str) -> Option<(String, String)> {
    Some(("Your text wasn't saved".to_owned(), text.to_owned()))
}

/// The system ends Noura while you type in a field that another app wrote:
/// that change stays, and at each start the notice offers your text until you
/// copy or dismiss it.
pub(crate) fn waits_for_the_next_start(
    ui: &mut Ui,
    app_data: &Path,
    own: &Path,
    theirs: &str,
    typed: &str,
) {
    ui.state_mut().save_before_exit();
    // Something else you do can take the notice away too, which says nothing
    // about the text.
    for ending in ["Later", "Replaced", "Copy text"] {
        let mut next = harness(app_data, FakePicker::default());
        wait_until(&mut next, |ui| ui.state().app().notice().is_some());
        settle(&mut next);
        assert_eq!(unsaved(&next), offers(typed), "{ending}");
        assert_eq!(std::fs::read_to_string(own).unwrap(), theirs);
        if ending == "Replaced" {
            next.state_mut().app_mut().dismiss_notice();
        }
        if ending == "Copy text" {
            next.get_by_role_and_label(Role::Button, ending).click();
            settle(&mut next);
            assert!(next.state().app().notice().is_none());
        }
        next.state_mut().save_before_exit();
    }
    let mut next = harness(app_data, FakePicker::default());
    settle(&mut next);
    assert!(next.state().app().workspace().is_some());
    assert_eq!(unsaved(&next), None);
}

/// You left the field just before, you're still in it, or the notice shows
/// already: it's the same.
#[test]
fn text_a_task_didnt_take_waits_for_the_next_start_when_the_system_ends_noura() {
    for when in ["left", "typing", "told"] {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let ui = &mut scene.harness;
        select_task(ui, OWN);
        type_over(ui, "Description", "Typed.");
        let own = task_path(&scene.folder, OWN);
        let theirs = files::task("b", "status: todo\n", "Theirs.\n");
        std::fs::write(&own, &theirs).unwrap();
        if when != "typing" {
            ui.key_press(Key::Tab);
            ui.step();
        }
        if when == "told" {
            wait_until(ui, |ui| ui.state().app().notice().is_some());
        }
        waits_for_the_next_start(ui, &scene.app_data, &own, &theirs, "Typed.");
    }
}

/// The same for an event.
#[test]
fn text_an_event_didnt_take_waits_for_the_next_start_when_the_system_ends_noura() {
    let Some(mut scene) = events() else {
        return;
    };
    let ui = &mut scene.harness;
    open_event(ui, DENTIST, "Dentist");
    type_over(ui, "Notes", "Typed.");
    let own = scene.folder.join("Events/Dentist.md");
    let theirs = std::fs::read_to_string(&own)
        .unwrap()
        .replace("Same.", "Theirs.");
    std::fs::write(&own, &theirs).unwrap();
    waits_for_the_next_start(ui, &scene.app_data, &own, &theirs, "Typed.");
}

/// A plugin that's stuck when the system ends Noura holds it no longer than
/// before, and your text waits for the next start.
#[test]
fn text_a_stuck_plugin_didnt_take_waits_for_the_next_start() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let ui = &mut scene.harness;
    select_task(ui, OWN);
    type_over(ui, "Description", "Typed.");
    ui.state().app().pause_plugin_for_testing(TASKS_PAGE, true);
    let start = Instant::now();
    ui.state_mut().save_before_exit();
    assert!(start.elapsed() < LIMIT + Duration::from_secs(1));
    let mut next = harness(&scene.app_data, FakePicker::default());
    wait_until(&mut next, |ui| ui.state().app().notice().is_some());
    assert_eq!(unsaved(&next), offers("Typed."));
}

/// Two windows held text when the system ended Noura: the notice offers one
/// after the other.
#[test]
fn every_window_s_text_waits_for_the_next_start() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let ui = &mut scene.harness;
    select_task(ui, OWN);
    type_over(ui, "Description", "First.");
    let theirs = files::task("b", "status: todo\n", "Theirs.\n");
    std::fs::write(task_path(&scene.folder, OWN), &theirs).unwrap();
    let second = ui.state_mut().app_mut().new_window().unwrap();
    let platform = app_core::Platform::current();
    let mut second = test_window(second, platform, FakePicker::default(), ());
    kit::open_page(&mut second, "Tasks");
    select_task(&mut second, OTHER);
    type_over(&mut second, "Description", "Second.");
    let theirs = files::task("a", "status: todo\n", "Theirs.\n");
    std::fs::write(task_path(&scene.folder, OTHER), &theirs).unwrap();
    ui.state_mut().save_before_exit();
    second.state_mut().save_before_exit();

    let mut next = harness(&scene.app_data, FakePicker::default());
    wait_until(&mut next, |ui| ui.state().app().notice().is_some());
    for text in ["First.", "Second."] {
        settle(&mut next);
        assert_eq!(unsaved(&next), offers(text));
        next.get_by_role_and_label(Role::Button, "Dismiss").click();
    }
    settle(&mut next);
    assert!(next.state().app().notice().is_none());
}

/// Nothing shows at the next start for text the system's quit saved.
#[test]
fn text_saved_as_the_system_ends_noura_says_nothing_at_the_next_start() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let ui = &mut scene.harness;
    select_task(ui, OWN);
    type_over(ui, "Description", "Typed.");
    ui.state_mut().save_before_exit();
    let mut next = harness(&scene.app_data, FakePicker::default());
    settle(&mut next);
    assert!(next.state().app().workspace().is_some());
    assert!(next.state().app().notice().is_none());
}

/// How long Noura waits, at most, for a plugin to save what you still typed.
const LIMIT: Duration = Duration::from_secs(3);

/// The ways a window goes that wait for what you still type, each with
/// whether it went.
pub(crate) type Goes = (&'static str, fn(&mut Ui, &Path), fn(&Ui) -> bool);
const GOES: [Goes; 4] = [
    (
        "close",
        |ui, _| ui.state_mut().close_window(),
        |ui| ui.state().is_closed(),
    ),
    (
        "quit",
        |ui, _| ui.state_mut().app_mut().request_quit(),
        |ui| ui.state().is_quitting(),
    ),
    (
        "switch",
        |ui, elsewhere| {
            let next = elsewhere.join("Elsewhere");
            ui.state_mut().app_mut().create_workspace(next);
        },
        |ui| {
            let workspace = ui.state().app().workspace();
            workspace.is_some_and(|workspace| workspace.name() == "Elsewhere")
        },
    ),
    (
        "end",
        |ui, _| {
            ui.state_mut().save_before_exit();
        },
        |_| true,
    ),
];

/// Leave the kit plugin's Details page in the way `goes` with `typed` in its
/// Remark, or nothing, while the plugin does nothing at all when `paused`.
/// Returns how long the window waited for the plugin, if it did. Drawing and
/// opening a workspace take their own time, which doesn't count.
fn wait_to_go(
    (way, go, gone): Goes,
    typed: Option<&str>,
    paused: bool,
) -> Option<Option<Duration>> {
    let built = plugins::built("kit_plugin")?;
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::create_dir(elsewhere.path().join("Elsewhere")).unwrap();
    let mut opened = kit::opened(&built);
    let ui = &mut opened.harness;
    kit::open_page(ui, "Details");
    if let Some(typed) = typed {
        type_over(ui, "Remark", typed);
    } else {
        field(ui, "Remark").click();
        settle(ui);
    }
    if paused {
        let app = ui.state_mut().app_mut();
        app.pause_plugin_for_testing("plugin:kit:details", true);
        // It has something to do, which it never gets done.
        let event = PluginEvent::Pressed("nothing".to_owned());
        let place = PluginPlace::Page("plugin:kit:details".to_owned());
        app.send_plugin_event(&place, &event);
    }
    let waits = |ui: &Ui| ui.state().app().typing_waits_for_testing().to_vec();
    let before = waits(ui).len();
    let stayed = |ui: &Ui| ui.state().app().notice_text().is_some();
    go(ui, elsewhere.path());
    if !gone(ui) {
        ui.step();
    }
    let start = Instant::now();
    // The wait began by now, so the first frame past the limit ends it.
    let mut frames_past = 0;
    while !gone(ui) && !stayed(ui) {
        assert!(start.elapsed() < 40 * LIMIT, "{way} never went");
        if waits(ui).len() == before && typed.is_some() && start.elapsed() > LIMIT {
            frames_past += 1;
            assert!(frames_past < 2, "{way} still waits after {LIMIT:?}");
        }
        ui.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let all = waits(ui).split_off(before);
    assert!(all.len() < 2, "{way} waited more than once: {all:?}");
    // Only a plugin that is stuck with your text keeps the window, once.
    let stuck = paused && typed.is_some() && way != "end";
    assert_eq!(stayed(ui) && !gone(ui), stuck, "{way} with {typed:?}");
    if stuck {
        let notice = ui.state().app().notice().expect("the notice").clone();
        assert_eq!(notice.title, "Your text wasn't saved", "{way}");
        assert_eq!(notice.message, "Noura couldn't save this text.", "{way}");
        assert_eq!(ui.state().app().notice_text(), typed, "{way}");
        ui.run_steps(5);
        assert!(!gone(ui), "{way} went by itself");
        go(ui, elsewhere.path());
        let start = Instant::now();
        while !gone(ui) {
            // Opening a workspace takes its own time.
            let most = if way == "switch" {
                40 * LIMIT
            } else {
                LIMIT / 3
            };
            assert!(start.elapsed() < most, "{way} waited again");
            ui.step();
        }
        assert_eq!(waits(ui).len(), before + 1, "{way} waited again");
    }
    Some(all.first().copied())
}

/// A window waits for a plugin to take what you typed for at most [`LIMIT`].
/// If the plugin is stuck, the window stays open once and offers your text to
/// copy, then goes at once. A plugin that crashes doesn't keep it, and the
/// system ending Noura never waits longer.
#[test]
fn a_stuck_plugin_keeps_a_window_with_unsent_text_open_once() {
    for goes in GOES {
        for typed in ["Hang.", "Crash."] {
            if wait_to_go(goes, Some(typed), false).is_none() {
                return;
            }
        }
        let waited = wait_to_go(goes, Some("Typed."), true).unwrap();
        assert!(waited >= Some(LIMIT), "{} waited {waited:?}", goes.0);
    }
}

/// Two windows hold text that a stuck plugin doesn't take: quitting stays
/// once in both, and quitting again goes at once.
#[test]
fn a_stuck_plugin_holds_a_quit_once_for_every_window() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let ui = &mut scene.harness;
    let mut second = ui.state_mut().app_mut().new_window().unwrap();
    second.open_page(TASKS_PAGE, OpenAs::Kept);
    select_task(ui, OWN);
    type_over(ui, "Description", "Mine.");
    let place = PluginPlace::Page(TASKS_PAGE.to_owned());
    let field = app_core::Field {
        node: format!("selected-description:{OTHER_ID}"),
        value: app_core::InputValue::Multiline("Second.".to_owned()),
    };
    second.hold_plugin_text(&place, field, Some("Same."));
    ui.state().app().pause_plugin_for_testing(TASKS_PAGE, true);
    ui.state_mut().app_mut().request_quit();
    let start = Instant::now();
    while ui.state().app().notice_text().is_none() || second.notice_text().is_none() {
        assert!(start.elapsed() < 10 * LIMIT, "it never said so");
        assert!(!ui.state_mut().app_mut().take_quit());
        ui.step();
        second.poll();
    }
    assert_eq!(ui.state().app().notice_text(), Some("Mine."));
    assert_eq!(second.notice_text(), Some("Second."));
    ui.state_mut().app_mut().request_quit();
    let start = Instant::now();
    while !ui.state().is_quitting() {
        assert!(start.elapsed() < LIMIT / 3, "it waited again");
        ui.step();
        second.poll();
    }
}

/// This window's text wasn't saved, which ends the quit while the other one
/// still waits for a plugin that got stuck. Quitting again meanwhile goes on
/// with that wait, so the other window says that its text wasn't saved too,
/// 3 seconds after the first quit at most. The next quit goes at once.
#[test]
fn quitting_again_waits_until_every_window_said_what_wasnt_saved() {
    // The other window may see that the first quit ended before or after you
    // quit again, and you may quit again in either.
    for (sees, asks_there) in [(true, false), (false, false), (true, true)] {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        select_task(ui, OWN);
        type_over(ui, "Description", "Mine.");
        let mut second = ui.state_mut().app_mut().new_window().unwrap();
        let place = PluginPlace::Page(TASKS_PAGE.to_owned());
        let field = app_core::Field {
            node: format!("selected-description:{OTHER_ID}"),
            value: app_core::InputValue::Multiline("Second.".to_owned()),
        };
        second.hold_plugin_text(&place, field, Some("Same."));
        let own = task_path(&folder, OWN);
        std::fs::write(&own, files::task("b", "status: todo\n", "Theirs.\n")).unwrap();
        ui.state_mut().app_mut().request_quit();
        // The plugin refuses this window's text, then gets stuck, before the
        // windows look again.
        std::thread::sleep(Duration::from_secs(1));
        ui.state().app().pause_plugin_for_testing(TASKS_PAGE, true);
        // The other window hears of the quit here, and waits from now on.
        let asked = Instant::now();
        second.poll();
        assert!(second.is_leaving() && second.notice_text().is_none());
        while ui.state().app().notice_text().is_none() {
            assert!(asked.elapsed() < LIMIT, "this window never said so");
            ui.step();
        }
        if sees {
            second.poll();
        }

        let quits = |ui: &mut Ui, second: &mut app_core::App| {
            ui.step();
            second.poll();
            ui.state().is_quitting() || second.take_quit()
        };
        let ask = |ui: &mut Ui, second: &mut app_core::App| {
            if asks_there {
                second.request_quit();
            } else {
                ui.state_mut().app_mut().request_quit();
            }
        };
        ask(ui, &mut second);
        while second.notice_text().is_none() {
            assert!(!quits(ui, &mut second), "it quit without a word");
            assert!(asked.elapsed() < LIMIT + LIMIT / 3, "it waits on");
        }
        assert_eq!(second.notice_text(), Some("Second."));
        assert_eq!(ui.state().app().notice_text(), Some("Mine."));
        for _ in 0..5 {
            assert!(!quits(ui, &mut second), "it quit by itself");
        }

        ask(ui, &mut second);
        let again = Instant::now();
        while !quits(ui, &mut second) {
            assert!(again.elapsed() < LIMIT / 3, "it waited again");
        }
    }
}

/// With nothing unsent in a field, a window goes at once, even while a plugin
/// is stuck.
#[test]
fn nothing_waits_for_a_plugin_when_no_field_holds_unsent_text() {
    for goes in GOES {
        let Some(waited) = wait_to_go(goes, None, true) else {
            return;
        };
        assert_eq!(waited, None, "{} waited", goes.0);
    }
}

#[test]
fn text_you_still_type_is_saved_before_another_workspace_opens() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let ui = &mut scene.harness;
    select_task(ui, OWN);
    type_over(ui, "Description", "Typed.");
    let elsewhere = tempfile::tempdir().unwrap();
    let next = elsewhere.path().join("Elsewhere");
    std::fs::create_dir(&next).unwrap();
    ui.state_mut().app_mut().create_workspace(next);
    wait_until(ui, |ui| {
        let workspace = ui.state().app().workspace();
        workspace.is_some_and(|workspace| workspace.name() == "Elsewhere")
    });
    let own = std::fs::read_to_string(task_path(&scene.folder, OWN)).unwrap();
    assert!(own.contains("Typed."), "{own}");
}

/// The side panel shows a page of its own, which goes when you hide the
/// panel or close its tab.
#[test]
fn text_you_type_in_the_side_panel_is_saved_when_the_panel_goes() {
    for close_tab in [false, true] {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        select_task(ui, OWN);
        let app = ui.state_mut().app_mut();
        app.open_page("files", OpenAs::Kept);
        app.open_page_in_side_panel(TASKS_PAGE);
        settle(ui);
        wait_until(ui, |ui| held(ui, "Description").is_some());
        let before = contents(&folder);
        type_over(ui, "Description", "Typed.");
        let app = ui.state_mut().app_mut();
        if close_tab {
            let tab = app.active_side_tab().unwrap().id();
            app.close_side_tab(tab);
        } else {
            app.toggle_side_panel();
        }
        let own = task_path(&folder, OWN);
        wait_until(ui, |_| {
            std::fs::read_to_string(&own).unwrap().contains("Typed.")
        });
        assert_only(&own, &before, &folder);
    }
}

#[test]
fn a_subtask_s_name_you_still_type_is_saved_when_you_leave_the_page() {
    let Some(mut scene) = tasks("- [ ] Sand\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    select_task(ui, OWN);
    let before = contents(&folder);
    ui.get_by_role_and_label(Role::ListBoxOption, "Sand")
        .click_secondary();
    settle(ui);
    ui.get_by_role_and_label(Role::MenuItem, "Rename\u{2026}")
        .click();
    settle(ui);
    press_with(ui, Modifiers::COMMAND, Key::A);
    ui.event(Event::Text("Scrape".to_owned()));
    settle(ui);
    press_with(ui, Modifiers::COMMAND, Key::T);
    let own = task_path(&folder, OWN);
    wait_until(ui, |_| {
        std::fs::read_to_string(&own).unwrap().contains("Scrape")
    });
    assert_only(&own, &before, &folder);
}

/// Where the row of `own` is in the list `list`, once it shows. A count may
/// follow its name.
fn row_in(ui: &Ui, list: &str, own: &str) -> Option<Pos2> {
    ui.query_by_role_and_label(Role::ListBox, list)?
        .query_all_by_role(Role::ListBoxOption)
        .find(|row| {
            let label = row.accesskit_node().label().unwrap_or_default();
            label.split(", ").next() == Some(own)
        })
        .map(|row| row.rect().left_center() + vec2(40.0, 0.0))
}

/// Start renaming `own` in the list `list` with the menu item `rename`, and
/// type `typed` in the field `label`.
fn start_rename(
    ui: &mut Ui,
    (list, own): (&str, &str),
    (rename, label): (&str, &str),
    typed: &str,
) {
    wait_until(ui, |ui| row_in(ui, list, own).is_some());
    let at = row_in(ui, list, own).unwrap();
    for pressed in [true, false] {
        ui.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    settle(ui);
    ui.get_by_role_and_label(Role::MenuItem, rename).click();
    wait_until(ui, |ui| held(ui, label).is_some());
    type_over(ui, label, typed);
}

/// A scene, the page that opens it again, the list that holds the thing to
/// rename, its name, the menu item and the field that rename it, and where it
/// is under a name.
type Renamed = (
    fn() -> Option<Scene>,
    &'static str,
    (&'static str, &'static str),
    (&'static str, &'static str),
    fn(&Path, &str) -> bool,
);

/// The Tasks page with the list Groceries.
fn lists() -> Option<Scene> {
    let mut scene = tasks("Same.\n")?;
    std::fs::create_dir_all(scene.folder.join("tasks/Groceries")).unwrap();
    settle(&mut scene.harness);
    Some(scene)
}

const RENAMED: [Renamed; 4] = [
    (
        || tasks("Same.\n"),
        "Tasks",
        ("No date", OWN),
        ("Rename\u{2026}", "Task name"),
        |folder, name| task_path(folder, name).exists(),
    ),
    (
        lists,
        "Tasks",
        ("My lists", "Groceries"),
        ("Rename\u{2026}", "List name"),
        |folder, name| folder.join("tasks").join(name).is_dir(),
    ),
    (
        projects,
        "Projects",
        ("Projects", "Yard"),
        ("Rename", "Project name"),
        |folder, name| named(folder, "project_01jbcdefghjkmnpqrstvwxyz0k") == [name],
    ),
    (
        events,
        "Calendar",
        ("Calendars", "Home"),
        ("Rename", "Calendar name"),
        |folder, name| folder.join(format!("Calendars/{name}.md")).exists(),
    ),
];

/// A name you still type in a row or the sidebar is saved when you open
/// another page, as it is when you click beside the field. The row shows it
/// once you come back.
#[test]
fn a_name_you_still_type_is_saved_when_you_leave_the_page() {
    for (scene, page, (list, own), field, is_named) in RENAMED {
        let Some(mut scene) = scene() else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        start_rename(ui, (list, own), field, "Renamed");
        assert!(is_named(&folder, own), "{list}");
        ui.get_by_role_and_label(Role::Link, "Files").click();
        wait_until(ui, |_| is_named(&folder, "Renamed"));
        assert!(!is_named(&folder, own), "{list}");
        ui.get_by_role_and_label(Role::Link, page).click();
        wait_until(ui, |ui| row_in(ui, list, "Renamed").is_some());
        assert_eq!(held(ui, field.1), None, "{list}");
        assert!(ui.state().app().notice().is_none(), "{list}");
    }
}

/// Escape gives up a new name and an empty name is none, also when you then
/// open another page.
#[test]
fn a_name_you_gave_up_or_emptied_changes_nothing_when_you_leave_the_page() {
    for (scene, _, row, field, _) in RENAMED {
        for escapes in [true, false] {
            let Some(mut scene) = scene() else {
                return;
            };
            let (ui, folder) = (&mut scene.harness, scene.folder.clone());
            start_rename(ui, row, field, if escapes { "Renamed" } else { "" });
            let before = contents(&folder);
            if escapes {
                press(ui, Key::Escape);
            }
            settle(ui);
            ui.get_by_role_and_label(Role::Link, "Files").click();
            settle(ui);
            assert!(contents(&folder) == before, "{row:?} {escapes}");
            assert!(ui.state().app().notice().is_none(), "{row:?} {escapes}");
        }
    }
}

/// The ways out of the page with a name still in its field: another page, and
/// those of [`GOES`].
pub(crate) fn ways_out() -> impl Iterator<Item = Goes> {
    let page: Goes = (
        "page",
        |ui, _| ui.get_by_role_and_label(Role::Link, "Files").click(),
        |_| true,
    );
    std::iter::once(page).chain(GOES)
}

/// Go out as `goes` says while you still type the name of `what`. The name is
/// on disk by the time the window or the workspace is gone, without a notice.
pub(crate) fn go_with_a_name(
    ui: &mut Ui,
    (way, go, gone): Goes,
    what: &str,
    is_saved: impl Fn() -> bool,
) {
    assert!(!is_saved(), "{what}, {way}");
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::create_dir(elsewhere.path().join("Elsewhere")).unwrap();
    go(ui, elsewhere.path());
    let start = Instant::now();
    while !gone(ui) {
        assert!(start.elapsed() < 40 * LIMIT, "{what}, {way} never went");
        ui.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    if way == "page" {
        wait_until(ui, |_| is_saved());
    }
    assert!(is_saved(), "{what}, {way}");
    assert_eq!(ui.state().app().notice_text(), None, "{what}, {way}");
}

/// With one window, a name you still type is saved however you leave: with
/// another page, another workspace, by closing the window or quitting, or as
/// the system ends Noura.
#[test]
fn a_name_you_still_type_is_saved_however_you_leave() {
    for (scene, _, row, field, is_named) in RENAMED {
        for goes in ways_out() {
            let Some(mut scene) = scene() else {
                return;
            };
            let (ui, folder) = (&mut scene.harness, scene.folder.clone());
            start_rename(ui, row, field, "Renamed");
            go_with_a_name(ui, goes, row.1, || is_named(&folder, "Renamed"));
            assert!(!is_named(&folder, row.1), "{row:?}");
        }
    }
}

/// So is the name of something new.
#[test]
fn a_new_name_you_still_type_is_saved_however_you_leave() {
    for (scene, _, _, button, label) in new_names() {
        for goes in ways_out() {
            let Some(mut scene) = scene() else {
                return;
            };
            let (ui, folder) = (&mut scene.harness, scene.folder.clone());
            start_new(ui, button, label);
            type_over(ui, label, "Made");
            go_with_a_name(ui, goes, button, || {
                folder.join("tasks/Made").is_dir()
                    || contents(&folder)
                        .keys()
                        .any(|path| path.file_stem().is_some_and(|stem| stem == "Made"))
            });
        }
    }
}

/// The name of a new task goes with the page too.
#[test]
fn a_new_task_you_still_name_is_made_when_you_leave_the_page() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    ui.get_by_role_and_label(Role::Button, "New task").click();
    wait_until(ui, |ui| held(ui, "New task name").is_some());
    type_over(ui, "New task name", "Buy seeds");
    ui.get_by_role_and_label(Role::Link, "Files").click();
    wait_until(ui, |_| task_path(&folder, "Buy seeds").exists());
    let after = contents(&folder);
    ui.get_by_role_and_label(Role::Link, "Tasks").click();
    settle(ui);
    assert_eq!(held(ui, "New task name"), None);
    assert!(contents(&folder) == after);
}

/// Another window picks another project, which closes the field in both: the
/// name changes neither project, and the notice holds it to copy.
#[test]
fn a_name_you_still_type_waits_in_the_notice_when_another_window_picks_another() {
    let Some(mut scene) = projects() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    start_rename(
        ui,
        ("Projects", "Yard"),
        ("Rename", "Project name"),
        "Renamed",
    );
    let before = contents(&folder);
    let picked = PluginEvent::Selected(Target {
        node: "sidebar-projects".to_owned(),
        item: "project_01jbcdefghjkmnpqrstvwxyz0h".to_owned(),
    });
    let place = PluginPlace::Sidebar("plugin:projects:projects".to_owned());
    in_another_window(ui, &place, &picked, None);
    wait_until(ui, |ui| ui.state().app().notice_text() == Some("Renamed"));
    settle(ui);
    assert!(contents(&folder) == before);
}

/// Do `event`, over the name `over` for a name, in another window's view at
/// `place`.
fn in_another_window(ui: &mut Ui, place: &PluginPlace, event: &PluginEvent, over: Option<&str>) {
    let mut second = ui.state_mut().app_mut().new_window().unwrap();
    second.send_plugin_text(place, event, over);
}

/// The view that holds the rename field of each of [`RENAMED`] and the field's
/// node ID.
fn rename_fields() -> [(PluginPlace, String); 4] {
    let sidebar = |page: &str| PluginPlace::Sidebar(page.to_owned());
    [
        (
            PluginPlace::Page(TASKS_PAGE.to_owned()),
            format!("rename-task:{OWN_ID}"),
        ),
        (sidebar(TASKS_PAGE), "rename-list-name:Groceries".to_owned()),
        (
            sidebar("plugin:projects:projects"),
            "rename-project:project_01jbcdefghjkmnpqrstvwxyz0k".to_owned(),
        ),
        (
            sidebar("plugin:calendar:calendar"),
            format!("rename-calendar:{}", scenes::HOME_CALENDAR),
        ),
    ]
}

/// Two windows show the rename field, and you name the thing in the other one
/// while a name you didn't finish is in this one: the newer name stays, and
/// the notice here holds yours.
#[test]
fn a_name_you_still_type_never_replaces_another_windows_newer_one() {
    for ((scene, _, row, field, is_named), (place, node)) in
        RENAMED.into_iter().zip(rename_fields())
    {
        let Some(mut scene) = scene() else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        start_rename(ui, row, field, "Unfinished");
        let newer = PluginEvent::Named(PluginNaming {
            node,
            name: "Newer".to_owned(),
        });
        in_another_window(ui, &place, &newer, Some(row.1));
        wait_until(ui, |ui| held(ui, field.1).is_none());
        settle(ui);
        assert!(is_named(&folder, "Newer"), "{row:?}");
        assert!(!is_named(&folder, "Unfinished"), "{row:?}");
        assert_eq!(
            ui.state().app().notice_text(),
            Some("Unfinished"),
            "{row:?}"
        );
    }
}

/// Two windows each hold a name of their own when a third one closes the field:
/// the notice in each holds the name typed there.
#[test]
fn each_windows_notice_holds_the_name_typed_in_it() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let row = ("No date", OWN);
    start_rename(ui, row, ("Rename\u{2026}", "Task name"), "Typed here");
    let before = contents(&folder);
    let place = PluginPlace::Page(TASKS_PAGE.to_owned());
    let node = format!("rename-task:{OWN_ID}");
    let mut second = ui.state_mut().app_mut().new_window().unwrap();
    second.set_plugin_name_draft(place.clone(), &node, OWN, "Typed there");
    in_another_window(ui, &place, &PluginEvent::Cancelled(node), None);
    wait_until(ui, |ui| ui.state().app().notice_text().is_some());
    settle(ui);
    second.poll();
    second.send_names_left(|_| true);
    assert_eq!(ui.state().app().notice_text(), Some("Typed here"));
    assert_eq!(second.notice_text(), Some("Typed there"));
    assert!(contents(&folder) == before);
}

/// Escape in another window ends the rename in both, and changes nothing.
#[test]
fn a_rename_you_cancel_in_another_window_changes_nothing() {
    for ((scene, _, row, field, _), (place, node)) in RENAMED.into_iter().zip(rename_fields()) {
        let Some(mut scene) = scene() else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        start_rename(ui, row, field, "Given up");
        let before = contents(&folder);
        in_another_window(ui, &place, &PluginEvent::Cancelled(node), None);
        wait_until(ui, |ui| held(ui, field.1).is_none());
        settle(ui);
        assert!(contents(&folder) == before, "{row:?}");
    }
}

/// The name leaves this window just after another one closed the field, before
/// this one shows that: it changes nothing, and the notice holds it.
#[test]
fn a_name_sent_after_another_window_closed_its_field_changes_nothing() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let row = ("No date", OWN);
    start_rename(ui, row, ("Rename\u{2026}", "Task name"), "Given up");
    let before = contents(&folder);
    let place = PluginPlace::Page(TASKS_PAGE.to_owned());
    let node = format!("rename-task:{OWN_ID}");
    in_another_window(ui, &place, &PluginEvent::Cancelled(node.clone()), None);
    let named = PluginEvent::Named(PluginNaming {
        node,
        name: "Given up".to_owned(),
    });
    let app = ui.state_mut().app_mut();
    app.send_plugin_text(&place, &named, Some(OWN));
    wait_until(ui, |ui| ui.state().app().notice_text() == Some("Given up"));
    settle(ui);
    assert!(contents(&folder) == before);
}

/// Open the field `label` for the name of something new with `button`.
fn start_new(ui: &mut Ui, button: &str, label: &str) {
    ui.get_by_role_and_label(Role::Button, button)
        .click_accesskit();
    wait_until(ui, |ui| held(ui, label).is_some());
    settle(ui);
}

/// Leave the page as its shortcut does, which doesn't take the keyboard from
/// the field first.
fn leave_page(ui: &mut Ui) {
    ui.get_by_role_and_label(Role::Link, "Files")
        .click_accesskit();
    settle(ui);
}

/// A scene, the view that holds the field for the name of something new, the
/// field's node ID, the button that opens it and its label.
type New = (
    fn() -> Option<Scene>,
    PluginPlace,
    &'static str,
    &'static str,
    &'static str,
);

fn new_names() -> [New; 4] {
    let page = |page: &str| PluginPlace::Page(page.to_owned());
    let sidebar = |page: &str| PluginPlace::Sidebar(page.to_owned());
    [
        (
            || tasks("Same.\n"),
            page(TASKS_PAGE),
            "new-task-name",
            "New task",
            "New task name",
        ),
        (
            lists,
            sidebar(TASKS_PAGE),
            "new-list-name",
            "New list",
            "List name",
        ),
        (
            projects,
            sidebar("plugin:projects:projects"),
            "new-project-name",
            "New project",
            "New project name",
        ),
        (
            events,
            sidebar("plugin:calendar:calendar"),
            "new-calendar-name",
            "New calendar",
            "Calendar name",
        ),
    ]
}

/// Escape in another window ends the name of something new in both. The field
/// opens again later, and you leave it empty.
#[test]
fn a_new_name_you_gave_up_in_another_window_never_comes_back() {
    for (scene, place, node, button, label) in new_names() {
        let Some(mut scene) = scene() else {
            return;
        };
        let (ui, folder) = (&mut scene.harness, scene.folder.clone());
        start_new(ui, button, label);
        type_over(ui, label, "Given up");
        let before = contents(&folder);
        let cancelled = PluginEvent::Cancelled(node.to_owned());
        in_another_window(ui, &place, &cancelled, None);
        wait_until(ui, |ui| held(ui, label).is_none());
        settle(ui);
        start_new(ui, button, label);
        assert_eq!(held(ui, label).as_deref(), Some(""), "{button}");
        leave_page(ui);
        assert!(contents(&folder) == before, "{button}");
    }
}

/// The name of a new list is taken, so you rename the list that has it. You
/// open the field again, leave it empty and go: no list comes of the first
/// name, and no notice tells again that it was taken.
#[test]
fn a_list_name_that_was_taken_never_comes_back() {
    let Some(mut scene) = lists() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    start_new(ui, "New list", "List name");
    type_over(ui, "List name", "Groceries");
    press(ui, Key::Enter);
    settle(ui);
    start_rename(
        ui,
        ("My lists", "Groceries"),
        ("Rename\u{2026}", "List name"),
        "Food",
    );
    press(ui, Key::Enter);
    wait_until(ui, |_| folder.join("tasks/Food").is_dir());
    settle(ui);
    start_new(ui, "New list", "List name");
    assert_eq!(held(ui, "List name").as_deref(), Some(""));
    leave_page(ui);
    assert!(!folder.join("tasks/Groceries").exists());
    assert_eq!(ui.state().app().notice_text(), None);
}

/// The list you rename is deleted elsewhere, which closes the field: the
/// notice holds the name to copy, also once you open another page.
#[test]
fn a_name_for_a_list_deleted_elsewhere_stays_in_the_notice() {
    let Some(mut scene) = lists() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    start_rename(
        ui,
        ("My lists", "Groceries"),
        ("Rename\u{2026}", "List name"),
        "Food",
    );
    std::fs::remove_dir(folder.join("tasks/Groceries")).unwrap();
    wait_until(ui, |ui| ui.state().app().notice_text() == Some("Food"));
    leave_page(ui);
    assert_eq!(ui.state().app().notice_text(), Some("Food"));
    assert!(!folder.join("tasks/Food").exists());
}

/// You save text and go on to another task at once, and another app puts back
/// exactly the text from before. The field shows that text, and going in and
/// out of it changes nothing.
#[test]
fn text_another_app_put_back_shows_and_stays() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    select_task(ui, OWN);
    let own = task_path(&folder, OWN);
    let before = std::fs::read(&own).unwrap();
    type_over(ui, "Description", "Mine.");
    select_task(ui, OTHER);
    let body = || std::fs::read_to_string(&own).unwrap();
    wait_until(ui, |_| body().ends_with("Mine.\n"));
    settle(ui);
    // The task you changed last is the lowest, so it goes up again.
    std::fs::write(&own, before).unwrap();
    wait_until(ui, |ui| row(ui, OWN).y < row(ui, OTHER).y);
    settle(ui);
    select_task(ui, OWN);
    settle(ui);
    assert_eq!(held(ui, "Description").as_deref(), Some("Same."));
    field(ui, "Description").click();
    settle(ui);
    press(ui, Key::Tab);
    settle(ui);
    assert!(body().ends_with("Same.\n"), "{}", body());
}

/// You type the text that was put back over once more, and this time it can't
/// be saved. It stays in the field for you to try again.
#[test]
fn text_that_saved_once_and_not_again_stays_in_the_field() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let own = task_path(&folder, OWN);
    let before = std::fs::read(&own).unwrap();
    let body = || std::fs::read_to_string(&own).unwrap();
    select_task(ui, OWN);
    type_over(ui, "Description", "Mine.");
    select_task(ui, OTHER);
    wait_until(ui, |_| body().ends_with("Mine.\n"));
    settle(ui);
    std::fs::write(&own, before).unwrap();
    wait_until(ui, |ui| row(ui, OWN).y < row(ui, OTHER).y);
    settle(ui);
    select_task(ui, OWN);
    assert_eq!(held(ui, "Description").as_deref(), Some("Same."));

    type_over(ui, "Description", "Mine.");
    read_only(&folder.join("tasks"), true);
    select_task(ui, OTHER);
    settle(ui);
    read_only(&folder.join("tasks"), false);
    assert!(body().ends_with("Same.\n"));
    select_task(ui, OWN);
    settle(ui);
    assert_eq!(held(ui, "Description").as_deref(), Some("Mine."));
}

/// A field whose node ID names no object sends nothing when its page or the
/// window goes: its plugin may show another plot by then.
#[test]
fn text_waits_in_a_field_without_its_object_s_id_when_the_page_goes() {
    let Some(built) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = kit::opened(&built);
    let ui = &mut opened.harness;
    kit::open_page(ui, "Details");
    type_over(ui, "Body", "Typed.");
    let says = "Alpha: \"Alpha\" \"\" \"Same.\"";
    kit::open_page(ui, "Pickers");
    kit::open_page(ui, "Details");
    assert!(ui.query_all_by_label_contains(says).next().is_some());
    assert_eq!(held(ui, "Body").as_deref(), Some("Typed."));
    field(ui, "Body").click();
    settle(ui);
    ui.state_mut().save_before_exit();
    settle(ui);
    assert!(ui.query_all_by_label_contains(says).next().is_some());
}

/// The page says which event didn't take your text, since the click that
/// left the field closed its popover, and the event says why once you open
/// it again.
#[test]
fn an_event_that_doesnt_take_your_text_says_so() {
    let Some(mut scene) = events() else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let says = |ui: &Ui, text: &str| ui.query_by_label(text).is_some();
    let why = NOT_SAVED;
    let page = "\u{201c}Dentist\u{201d} wasn't saved.";
    for to_other in [true, false] {
        open_event(ui, DENTIST, "Dentist");
        type_over(ui, "Notes", "Typed.");
        read_only(&folder.join("Events"), true);
        if to_other {
            open_event(ui, LUNCH, "Lunch");
        } else {
            press(ui, Key::Tab);
            wait_until(ui, |ui| says(ui, why));
            assert!(!says(ui, page));
            press(ui, Key::Escape);
        }
        wait_until(ui, |ui| says(ui, page));
        read_only(&folder.join("Events"), false);
        if to_other {
            press(ui, Key::Escape);
            assert!(says(ui, page));
        }

        open_event(ui, DENTIST, "Dentist");
        assert!(says(ui, why) && !says(ui, page));
        assert_eq!(held(ui, "Notes").as_deref(), Some("Typed."));
        type_over(ui, "Notes", &format!("Kept {to_other}."));
        press(ui, Key::Tab);
        wait_until(ui, |ui| !says(ui, why));
        press(ui, Key::Escape);
        assert!(!says(ui, page));
    }
}

/// The same for a task, once you select another.
#[test]
fn a_task_that_doesnt_take_your_text_says_so() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let page = format!("\u{201c}{OWN}\u{201d} wasn't saved.");
    let says = |ui: &Ui| ui.query_by_label(&page).is_some();
    let why = |ui: &Ui| {
        let mut why = ui.query_all_by_label_contains("Couldn't change the task");
        why.next().is_some()
    };
    select_task(ui, OWN);
    type_over(ui, "Description", "Typed.");
    read_only(&folder.join("tasks"), true);
    select_task(ui, OTHER);
    wait_until(ui, |ui| says(ui));
    assert!(!why(ui));
    read_only(&folder.join("tasks"), false);

    select_task(ui, OWN);
    assert!(why(ui) && !says(ui));
    assert_eq!(held(ui, "Description").as_deref(), Some("Typed."));
    field(ui, "Description").click();
    settle(ui);
    press(ui, Key::Tab);
    let own = task_path(&folder, OWN);
    wait_until(ui, |_| {
        std::fs::read_to_string(&own).unwrap().contains("Typed.")
    });
    select_task(ui, OTHER);
    assert!(!says(ui) && !why(ui));
}

/// Typing a subtask without pressing Return saves it when you close the
/// window, quit, switch workspace, or when the system ends Noura.
#[test]
fn a_subtask_you_still_type_is_saved_when_noura_goes() {
    for goes in GOES {
        let Some(mut scene) = tasks("Same.\n") else {
            return;
        };
        let (ui, own) = (&mut scene.harness, task_path(&scene.folder, OWN));
        select_task(ui, OWN);
        type_over(ui, "Add subtask", "Buy seeds");
        go_with_a_name(ui, goes, "add-subtask", || {
            std::fs::read_to_string(&own)
                .unwrap()
                .contains("- [ ] Buy seeds\n")
        });
    }
}

/// Typing a subtask without pressing Return saves it when you leave the page
/// or click another task, and empties the input field afterward. Escape still
/// cancels without adding it.
#[test]
fn a_subtask_you_still_type_saves_on_leave_and_blur_and_escape_cancels() {
    let Some(mut scene) = tasks("Same.\n") else {
        return;
    };
    let (ui, folder) = (&mut scene.harness, scene.folder.clone());
    let own = task_path(&folder, OWN);

    // Leaving the page without pressing Return adds the subtask and clears the box.
    select_task(ui, OWN);
    type_over(ui, "Add subtask", "First step");
    leave_page(ui);
    wait_until(ui, |_| {
        std::fs::read_to_string(&own)
            .unwrap()
            .contains("- [ ] First step\n")
    });
    kit::open_page(ui, "Tasks");
    settle(ui);
    assert_eq!(held(ui, "Add subtask").as_deref(), Some(""));

    // Selecting another task without pressing Return saves the subtask to the first task.
    type_over(ui, "Add subtask", "Second step");
    select_task(ui, OTHER);
    wait_until(ui, |_| {
        std::fs::read_to_string(&own)
            .unwrap()
            .contains("- [ ] Second step\n")
    });
    assert!(
        !std::fs::read_to_string(task_path(&folder, OTHER))
            .unwrap()
            .contains("Second step")
    );

    // Escape cancels without adding a subtask.
    select_task(ui, OWN);
    type_over(ui, "Add subtask", "Cancelled step");
    press(ui, Key::Escape);
    settle(ui);
    assert_eq!(held(ui, "Add subtask").as_deref(), Some(""));
    assert!(
        !std::fs::read_to_string(&own)
            .unwrap()
            .contains("Cancelled step")
    );
}
