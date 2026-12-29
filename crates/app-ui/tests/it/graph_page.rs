//! The Graph page through the real plugin, index and window: what it
//! shows, how it follows the files, and how you use it.

use std::time::{Duration, Instant};

use app_core::Platform;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, accesskit::Role, pos2};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::support::{
    plugins::GRAPH,
    scenes::{Draw, Stage, Ui},
    settle,
};

/// The Graph page of the workspace in `stage`, or `None` when the plugin
/// isn't built.
fn open(stage: Stage) -> Option<Ui> {
    // Drawn as on a Mac, where a character no test font has shows a box.
    let stage = stage.platform(Platform::MacOs);
    stage.install(&[GRAPH], true)?;
    let mut harness = stage.draw(Draw::Test).harness;
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, "Graph")
        .click();
    settle(&mut harness);
    rest(&mut harness);
    Some(harness)
}

fn garden() -> Stage {
    let stage = Stage::workspace("Garden");
    stage
        .write("Garden.md", "[[Soil]] and [[Seeds]] and [[Compost]]\n")
        .write("Soil.md", "[[Seeds]]\n")
        .write("Seeds.md", "Tomatoes.\n")
        .write("Alone.md", "Nothing.\n");
    stage
}

/// Let the placing thread and every fade finish.
fn rest(harness: &mut Ui) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(900) {
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Run frames until `ready` holds.
#[track_caller]
fn until(harness: &mut Ui, what: &str, ready: impl Fn(&Ui) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready(harness) {
        assert!(Instant::now() < deadline, "it never happened: {what}");
        harness.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn names(harness: &Ui) -> Vec<String> {
    let mut names: Vec<String> = harness
        .state()
        .graph_dots()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    names.sort();
    names
}

fn dot(harness: &Ui, name: &str) -> Pos2 {
    harness
        .state()
        .graph_dot(name)
        .unwrap_or_else(|| panic!("no dot is named {name}"))
}

fn place(harness: &Ui, name: &str) -> [f32; 2] {
    let dots = harness.state().graph_dots();
    dots.into_iter().find(|(dot, _)| dot == name).unwrap().1
}

fn click(harness: &mut Ui, at: Pos2, button: PointerButton, modifiers: Modifiers) {
    harness.event(Event::PointerMoved(at));
    harness.step();
    for pressed in [true, false] {
        harness.event_modifiers(
            Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers,
            },
            modifiers,
        );
        harness.step();
    }
    settle(harness);
}

fn press(harness: &mut Ui, key: Key) {
    harness.key_press(key);
    harness.step();
    harness.step();
}

/// What the canvas says of the dot the keyboard is on.
fn current(harness: &Ui) -> Option<String> {
    harness.get_by_role_and_label(Role::Canvas, "Graph").value()
}

fn tabs(harness: &Ui) -> Vec<String> {
    let tabs = harness.state().app().tabs();
    tabs.iter().map(|tab| tab.title().to_owned()).collect()
}

fn root(harness: &Ui) -> std::path::PathBuf {
    harness.state().app().workspace().unwrap().root().into()
}

/// Another app writes the file at `path`.
fn write(harness: &Ui, path: &str, text: &str) {
    let file = root(harness).join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
    report(harness, path);
}

/// Report that another app changed `path`. A loaded system can lose its
/// own report, and these tests aren't about that.
fn report(harness: &Ui, path: &str) {
    let app = harness.state().app();
    app.workspace().unwrap().inject_watch_event(&[path]);
}

#[test]
fn every_file_is_a_dot_and_the_legend_turns_kinds_off() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    assert_eq!(
        names(&harness),
        ["Alone", "Compost", "Garden", "Seeds", "Soil"]
    );
    let switch = |harness: &Ui, name: &str| {
        harness
            .get_by_role_and_label(Role::CheckBox, name)
            .accesskit_node()
            .toggled()
    };
    assert_eq!(
        switch(&harness, "No links"),
        Some(egui::accesskit::Toggled::True)
    );
    for name in ["No links", "Not created yet"] {
        harness.get_by_role_and_label(Role::CheckBox, name).click();
        settle(&mut harness);
    }
    until(&mut harness, "the dots leave", |harness| {
        names(harness) == ["Garden", "Seeds", "Soil"]
    });
    assert_eq!(
        switch(&harness, "No links"),
        Some(egui::accesskit::Toggled::False)
    );
    // The choice is the workspace's, in a file.
    let root = root(&harness);
    let mut kept = String::new();
    for entry in walk(&root) {
        kept.push_str(&std::fs::read_to_string(entry).unwrap_or_default());
    }
    assert!(
        kept.contains("no-links"),
        "the setting isn't in the workspace"
    );

    harness
        .get_by_role_and_label(Role::CheckBox, "No links")
        .click();
    settle(&mut harness);
    until(&mut harness, "the dot returns", |harness| {
        names(harness) == ["Alone", "Garden", "Seeds", "Soil"]
    });
}

fn walk(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[test]
fn a_change_moves_only_what_is_around_it() {
    let stage = Stage::workspace("Wood");
    for note in 0..120 {
        let mut text = format!("[[N{}]] [[N{}]]\n", note / 3, (note * 7 + 1) % 120);
        if note == 100 {
            // An object keeps its ID when another app renames its file.
            text.insert_str(
                0,
                "---\nid: project_01j00000000000000000000001\ntype: project\nstatus: active\n---\n",
            );
        }
        stage.write(&format!("N{note}.md"), &text);
    }
    let Some(mut harness) = open(stage) else {
        return;
    };
    let before = harness.state().graph_dots();
    assert_eq!(before.len(), 120);

    // Written by another app, in a burst.
    for new in 0..4 {
        write(&harness, &format!("New{new}.md"), "[[N100]]\n");
    }
    until(&mut harness, "the new notes show", |harness| {
        harness.state().graph_dots().len() == 124
    });
    let after = harness.state().graph_dots();
    let still = before
        .iter()
        .filter(|(name, at)| after.iter().any(|(other, now)| other == name && now == at))
        .count();
    assert!(still >= 80, "only {still} of 120 dots stayed");

    // A rename keeps its place and takes the links along.
    let at = place(&harness, "N100");
    let root = root(&harness);
    std::fs::rename(root.join("N100.md"), root.join("Oak.md")).unwrap();
    report(&harness, "N100.md");
    report(&harness, "Oak.md");
    until(&mut harness, "the new name shows", |harness| {
        // Its dot never leaves on the way.
        assert!(harness.state().graph_dots().len() >= 124);
        names(harness).contains(&"Oak".to_owned())
    });
    until(&mut harness, "its links follow it", |harness| {
        harness.state().graph_dots().len() == 124
    });
    let now = place(&harness, "Oak");
    let moved = ((now[0] - at[0]).powi(2) + (now[1] - at[1]).powi(2)).sqrt();
    assert!(moved < 40.0, "the renamed dot moved {moved}");

    std::fs::remove_file(root.join("New0.md")).unwrap();
    report(&harness, "New0.md");
    until(&mut harness, "the deleted note leaves", |harness| {
        harness.state().graph_dots().len() == 123
    });
}

#[test]
fn a_workspace_opens_on_the_same_picture_each_time() {
    let picture = || {
        let mut harness = open(garden())?;
        until(&mut harness, "it's placed", |harness| {
            harness.state().graph_dots().len() == 5
        });
        Some(harness.state().graph_dots())
    };
    let Some(first) = picture() else { return };
    assert_eq!(Some(first), picture());
}

#[test]
fn a_click_opens_a_dot_as_a_link_would() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    let before = tabs(&harness).len();
    let at = dot(&harness, "Seeds");
    click(&mut harness, at, PointerButton::Primary, Modifiers::COMMAND);
    assert!(tabs(&harness).contains(&"Seeds".to_owned()));
    assert_eq!(tabs(&harness).len(), before + 1);
}

#[test]
fn a_dot_for_a_note_nobody_created_offers_to_create_it() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    let at = dot(&harness, "Compost");
    click(&mut harness, at, PointerButton::Primary, Modifiers::NONE);
    harness.get_by_label("\u{201c}Compost\u{201d} isn't in this workspace yet.");
    harness
        .get_by_role_and_label(Role::Button, "Create")
        .click();
    settle(&mut harness);
    let root = root(&harness);
    assert!(root.join("Compost.md").exists());
}

#[test]
fn the_keyboard_finds_walks_and_opens() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    harness
        .get_by_role_and_label(Role::SearchInput, "Find")
        .focus();
    harness.step();
    harness.event(Event::Text("GARD\u{c9}".into()));
    harness.step();
    press(&mut harness, Key::Enter);
    let said = current(&harness).expect("the match is current");
    assert!(said.starts_with("Garden, linked with "), "{said}");
    for name in ["Soil", "Seeds", "Compost"] {
        assert!(said.contains(name), "{said}");
    }

    // Arrows reach a neighbor on some side.
    let mut reached = Vec::new();
    for (go, back) in [
        (Key::ArrowLeft, Key::ArrowRight),
        (Key::ArrowUp, Key::ArrowDown),
        (Key::ArrowRight, Key::ArrowLeft),
        (Key::ArrowDown, Key::ArrowUp),
    ] {
        press(&mut harness, go);
        reached.push(current(&harness).unwrap());
        press(&mut harness, back);
    }
    assert!(
        reached.iter().any(|said| !said.starts_with("Garden,")),
        "{reached:?}"
    );

    press(&mut harness, Key::Escape);
    assert_eq!(current(&harness), None);
    press(&mut harness, Key::ArrowDown);
    let said = current(&harness).expect("an arrow starts at the most linked");
    let name = said.split(", ").next().unwrap().to_owned();
    press(&mut harness, Key::Enter);
    settle(&mut harness);
    assert!(
        tabs(&harness).contains(&name),
        "{name}: {:?}",
        tabs(&harness)
    );
}

#[test]
fn a_screen_reader_lists_the_files_with_their_links() {
    let Some(harness) = open(garden()) else {
        return;
    };
    let list = harness.get_by_role_and_label(Role::List, "Files");
    let listed: Vec<String> = list
        .query_all_by_role(Role::ListItem)
        .filter_map(|item| item.accesskit_node().label())
        .collect();
    assert_eq!(listed.len(), 5, "{listed:?}");
    let alone = list.get_by_role_and_label(Role::ListItem, "Alone");
    assert_eq!(
        alone.accesskit_node().description().as_deref(),
        Some("no links")
    );
}

#[test]
fn a_double_click_on_nothing_shows_everything_again() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    let fitted = dot(&harness, "Garden");
    harness.event(Event::PointerMoved(fitted));
    harness.step();
    harness.event(Event::Zoom(3.0));
    rest(&mut harness);
    let far = dot(&harness, "Alone");
    let canvas = harness.get_by_role_and_label(Role::Canvas, "Graph").rect();
    let empty = canvas.left_top() + egui::vec2(24.0, 24.0);
    // Each event draws a frame, and a frame of a test lasts longer than a
    // double-click.
    harness
        .ctx
        .options_mut(|options| options.input_options.max_double_click_delay = 10.0);
    for _ in 0..2 {
        for pressed in [true, false] {
            harness.event(Event::PointerMoved(empty));
            harness.event(Event::PointerButton {
                pos: empty,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        harness.step();
    }
    rest(&mut harness);
    assert_ne!(dot(&harness, "Alone"), far);
    assert!(dot(&harness, "Garden").distance(fitted) < 1.0);
}

#[test]
fn reduce_motion_shows_the_settled_picture_at_once() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    harness
        .ctx
        .all_styles_mut(|style| style.animation_time = 0.0);
    harness.run_steps(2);
    let at = dot(&harness, "Garden");
    harness.event(Event::PointerMoved(at));
    harness.step();
    harness.event(Event::PointerMoved(pos2(4.0, 4.0)));
    harness.step();
    harness.step();
    let first = dot(&harness, "Garden");
    harness.run_steps(8);
    assert_eq!(dot(&harness, "Garden"), first);
}

#[test]
fn an_empty_workspace_says_what_to_do() {
    let Some(mut harness) = open(Stage::workspace("Empty")) else {
        return;
    };
    harness.get_by_label("No files yet");
    write(&harness, "First.md", "Hello.\n");
    until(&mut harness, "the first note shows", |harness| {
        names(harness) == ["First"]
    });
    harness.get_by_label("Type [[ in a note to link it to another file.");
    // One file stands in the middle at a sensible size.
    rest(&mut harness);
    let canvas = harness.get_by_role_and_label(Role::Canvas, "Graph").rect();
    assert!(dot(&harness, "First").distance(canvas.center()) < 60.0);

    write(&harness, "Second.md", "[[First]]\n");
    until(&mut harness, "the hint leaves", |harness| {
        harness
            .query_by_label("Type [[ in a note to link it to another file.")
            .is_none()
    });
}

#[test]
fn odd_names_draw() {
    let long = "a very long name ".repeat(12);
    let stage = Stage::workspace("Odd");
    stage
        .write(&format!("{}.md", long.trim()), "[[計画]] [[Привет]]\n")
        .write("計画.md", "[[مرحبا]]\n")
        .write("Привет.md", "x\n")
        .write("مرحبا.md", "x\n")
        .write("Home/Plan.md", "x\n")
        .write("Work/Plan.md", "x\n");
    let Some(harness) = open(stage) else { return };
    let names = names(&harness);
    assert_eq!(names.len(), 6);
    for name in ["計画", "Привет", "مرحبا", "Home/Plan", "Work/Plan"] {
        assert!(names.contains(&name.to_owned()), "{names:?}");
    }
}

#[test]
fn pages_closed_leave_no_graph_behind() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    let at = dot(&harness, "Seeds");
    click(&mut harness, at, PointerButton::Primary, Modifiers::NONE);
    harness.run_steps(3);
    assert!(
        harness.state().graph_dots().is_empty() || tabs(&harness).contains(&"Graph".to_owned())
    );
}

const PAGE: &str = "plugin:graph:graph";

/// How many times the page was drawn, and the links read for it.
fn work(harness: &Ui) -> (u64, u64) {
    let work = harness.state().app().plugin_work_for_testing(PAGE);
    (work.draws, work.links_read)
}

/// Write `path` as another app does, and wait until Noura has it.
fn change(harness: &mut Ui, path: &str) {
    write(harness, path, "Nothing links here.\n");
    let name = path.trim_end_matches(".md").to_owned();
    until(harness, "the file tree has the file", |harness| {
        harness
            .query_all_by_role(Role::TreeItem)
            .any(|item| item.accesskit_node().label().as_deref() == Some(&name))
    });
    rest(harness);
}

/// Changes while nobody looks at the Graph page cost no draw and no look
/// at the links, after the one that may be on its way.
fn costs_nothing(harness: &mut Ui, folder: &str) {
    change(harness, &format!("{folder} first.md"));
    let before = work(harness);
    for name in ["one", "two", "three"] {
        change(harness, &format!("{folder} {name}.md"));
    }
    assert_eq!(work(harness), before);
}

fn stayed(before: &[(String, [f32; 2])], after: &[(String, [f32; 2])]) -> usize {
    before.iter().filter(|dot| after.contains(dot)).count()
}

#[test]
fn a_graph_in_a_background_tab_costs_nothing_until_it_shows() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    let app = harness.state_mut().app_mut();
    let graph = app.active_tab().unwrap().id();
    app.open_page_in_new_tab("files");
    rest(&mut harness);
    let dots = harness.state().graph_dots();
    costs_nothing(&mut harness, "Tab");

    harness.state_mut().app_mut().activate_tab(graph);
    until(&mut harness, "every new note shows", |harness| {
        names(harness).len() == dots.len() + 4
    });
    rest(&mut harness);
    assert!(stayed(&dots, &harness.state().graph_dots()) >= 4);

    // On screen again, it follows the files again.
    write(&harness, "Live.md", "[[Seeds]]\n");
    until(&mut harness, "the new note shows", |harness| {
        names(harness).contains(&"Live".to_owned())
    });
}

#[test]
fn a_closed_graph_costs_nothing_and_opens_with_its_dots_where_they_were() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    let dots = harness.state().graph_dots();
    let app = harness.state_mut().app_mut();
    let graph = app.active_tab().unwrap().id();
    app.open_page_in_new_tab("files");
    app.close_tab(graph);
    rest(&mut harness);
    costs_nothing(&mut harness, "Closed");

    harness.state_mut().app_mut().open_page_in_new_tab(PAGE);
    until(&mut harness, "every new note shows", |harness| {
        names(harness).len() == dots.len() + 4
    });
    rest(&mut harness);
    assert!(stayed(&dots, &harness.state().graph_dots()) >= 4);
}

#[test]
fn a_graph_in_the_side_panel_follows_the_files_while_it_shows() {
    let Some(mut harness) = open(garden()) else {
        return;
    };
    let app = harness.state_mut().app_mut();
    let graph = app.active_tab().unwrap().id();
    app.open_page_in_new_tab("files");
    app.close_tab(graph);
    app.open_page_in_side_panel(PAGE);
    rest(&mut harness);
    write(&harness, "Beside.md", "[[Seeds]]\n");
    until(&mut harness, "the new note shows", |harness| {
        names(harness).contains(&"Beside".to_owned())
    });

    harness.state_mut().app_mut().set_side_panel_shown(false);
    rest(&mut harness);
    costs_nothing(&mut harness, "Panel");
    harness.state_mut().app_mut().set_side_panel_shown(true);
    until(&mut harness, "every new note shows", |harness| {
        names(harness).len() == 5 + 1 + 4
    });
}

/// `cargo test --release -p app-ui --test it graph_page::a_large -- --ignored --nocapture`,
/// with the plugin built for release too.
#[test]
#[ignore = "times large workspaces, which means something only in a release build"]
fn a_large_workspace_opens_and_follows_changes() {
    for count in [5_000_usize, 20_000] {
        let stage = Stage::workspace("Large");
        for note in 0..count {
            let text = format!(
                "[[N{}]] [[N{}]] [[N{}]]\n",
                note / 8,
                (note * 7 + 1) % count,
                (note + 11) % count
            );
            stage.write(&format!("F{}/N{note}.md", note % 40), &text);
        }
        let start = Instant::now();
        let mut harness = open(stage).expect("the Graph plugin is built");
        until(&mut harness, "it's placed", |harness| {
            harness.state().graph_dots().len() == count
        });
        println!("{count} files: open after {:?}", start.elapsed());
        rest(&mut harness);
        std::thread::sleep(Duration::from_secs(5));
        rest(&mut harness);

        let start = Instant::now();
        write(&harness, "New.md", "[[N100]]\n");
        until(&mut harness, "the new note shows", |harness| {
            harness.state().graph_dots().len() == count + 1
        });
        println!("{count} files: a new note after {:?}", start.elapsed());
        let start = Instant::now();
        for _ in 0..20 {
            harness.step();
        }
        println!("{count} files: a still frame {:?}", start.elapsed() / 20);

        // The plugin's own work on a change, with its page open and closed.
        let per_change = |harness: &mut Ui, folder: &str| {
            let before = harness.state().app().plugin_work_for_testing(PAGE);
            for change in 0..5 {
                write(harness, &format!("{folder}{change}.md"), "[[N100]]\n");
                rest(harness);
                rest(harness);
            }
            let after = harness.state().app().plugin_work_for_testing(PAGE);
            println!(
                "{count} files, {folder}: {:?} a change, {} draws, {} link reads",
                after.on_changes.saturating_sub(before.on_changes) / 5,
                after.draws - before.draws,
                after.links_read - before.links_read
            );
        };
        per_change(&mut harness, "Open");
        let app = harness.state_mut().app_mut();
        let graph = app.active_tab().unwrap().id();
        app.open_page_in_new_tab("files");
        app.close_tab(graph);
        write(&harness, "Between.md", "");
        rest(&mut harness);
        rest(&mut harness);
        per_change(&mut harness, "Closed");
    }
}
