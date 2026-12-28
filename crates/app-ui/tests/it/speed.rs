//! How long what you do takes to show, in a generated workspace of 4,700
//! files in about 1,050 folders with 1,000 tasks, or with
//! `NOURA_SPEED_FILES=50000`, one of 50,000 files with 10,000 tasks. It
//! times the app's own work on the CPU, not the GPU's drawing. Run it in
//! release while the computer is quiet:
//! `cargo test -p app-ui --release --test it -- speed:: --ignored --nocapture`.

use std::{
    fmt::Write as _,
    path::Path,
    time::{Duration, Instant},
};

use app_core::{App, Platform};
use egui::{Event, Key, Modifiers, accesskit::Role};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::support::{
    FakePicker, FakeSystem, create_workspace,
    files::write,
    plugins::{self, CALENDAR, CHAT, ORBS, PROJECTS, TASKS},
    scenes::Ui,
    settle, test_window,
};

/// The workspace's folder.
static ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

const NOW: &str = "2026-10-21T15:00:00Z";
/// How many times each action runs: `NOURA_SPEED_TIMES`, or 12.
fn times() -> usize {
    std::env::var("NOURA_SPEED_TIMES")
        .ok()
        .and_then(|times| times.parse().ok())
        .unwrap_or(12)
}

fn id(kind: &str, number: usize) -> String {
    format!("{kind}_01jbcdefghjkmnpqrst{number:07}")
}

fn head(kind: &str, number: usize, more: &str) -> String {
    format!(
        "---\nid: {}\ntype: {kind}\n{more}created: 2026-10-01T10:00:00Z\n\
         updated: 2026-10-01T10:00:00Z\n---\n",
        id(kind, number)
    )
}

/// Fill `root` with `files` files, about a fifth of them tasks.
fn fill(root: &Path, files: usize) {
    let tasks = if files > 5_000 {
        files / 5
    } else {
        1_000.min(files / 4)
    };
    let projects = 40;
    let events = 200;
    for number in 0..projects {
        let text = head("project", number, "status: active\n") + "Overview.\n";
        write(
            root,
            &format!("Projects/P{number:02}/P{number:02}.md"),
            &text,
        );
    }
    for number in 0..tasks {
        let status = ["todo", "todo", "in-progress", "done"][number % 4];
        let more = format!(
            "status: {status}\npriority: medium\ndue: 2026-{:02}-{:02}\nproject: '[[P{:02}]]'\n",
            10 + number % 3,
            1 + number % 28,
            number % projects
        );
        let text = head("task", number, &more) + "Notes on the task.\n";
        let folder = number % 60;
        write(
            root,
            &format!("Tasks/T{folder:02}/Task {number:05}.md"),
            &text,
        );
    }
    for number in 0..events {
        let day = 1 + number % 28;
        let more = format!("start: 2026-10-{day:02}T14:00:00Z\nend: 2026-10-{day:02}T15:00:00Z\n");
        write(
            root,
            &format!("Events/Event {number:03}.md"),
            &head("event", number, &more),
        );
    }
    let mut paragraph = String::new();
    for word in 0..200 {
        write!(paragraph, "word{} ", word * 7 % 97).unwrap();
    }
    for number in 0..files.saturating_sub(projects + tasks + events + 3) {
        let text = format!(
            "{}# Note {number}\n\n{paragraph}\n\nSee [[Note {:05}]].\n",
            head("note", number, ""),
            number / 2
        );
        let (area, folder) = (number % 25, number % 950);
        write(
            root,
            &format!("Notes/A{area:02}/F{folder:03}/Note {number:05}.md"),
            &text,
        );
    }
    let long =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../editor-egui/tests/fixtures/large-note.md");
    write(root, "Long.md", &std::fs::read_to_string(long).unwrap());
    write(root, "Short.md", "A short note.\n");
    write(root, "Other.md", "Another short note.\n");
}

/// The times one action took: until it showed, and the longest frame.
struct Report(Vec<(String, Vec<Duration>, Vec<Duration>)>);

impl Report {
    fn add(&mut self, name: &str, shown: Duration, longest: Duration) {
        match self.0.iter_mut().find(|(known, ..)| known == name) {
            Some((_, all, frames)) => {
                all.push(shown);
                frames.push(longest);
            }
            None => self.0.push((name.to_owned(), vec![shown], vec![longest])),
        }
    }

    fn print(&mut self) {
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        let at = |times: &mut Vec<Duration>, percent: usize| {
            times.sort();
            ms(times[(times.len() * percent).div_ceil(100).max(1) - 1])
        };
        println!("SPEED\taction\tmedian ms\tp95 ms\tlongest frame median\tlongest frame p95");
        for (name, shown, frames) in &mut self.0 {
            println!(
                "SPEED\t{name}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
                at(shown, 50),
                at(shown, 95),
                at(frames, 50),
                at(frames, 95)
            );
        }
    }

    /// Do `act`, draw frames until `done`, and note the time. What still
    /// works after that isn't counted.
    #[track_caller]
    fn time(
        &mut self,
        name: &str,
        ui: &mut Ui,
        act: impl FnOnce(&mut Ui),
        done: impl Fn(&Ui) -> bool,
    ) {
        let mut longest = Duration::ZERO;
        let start = Instant::now();
        act(ui);
        loop {
            let frame = Instant::now();
            ui.step();
            longest = longest.max(frame.elapsed());
            let shown = start.elapsed();
            if done(ui) {
                self.add(name, shown, longest);
                break;
            }
            if shown > Duration::from_secs(20) {
                println!("SPEED\t{name}\tnever showed");
                break;
            }
        }
        settle(ui);
    }
}

fn rail(ui: &Ui, title: &str) {
    ui.get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, title)
        .click();
}

fn has(ui: &Ui, role: Role, label: &str) -> bool {
    ui.query_by_role_and_label(role, label).is_some()
}

fn chosen(ui: &Ui, view: &str) -> bool {
    ui.query_by_role_and_label(Role::ListBox, "Views")
        .and_then(|views| views.query_by_role_and_label(Role::ListBoxOption, view))
        .is_some_and(|row| row.accesskit_node().is_selected() == Some(true))
}

/// The labels of the rows on the page, which tell one view from another.
fn first_rows(ui: &Ui) -> Vec<String> {
    ui.query_all_by_role(Role::ListBoxOption)
        .filter_map(|row| row.accesskit_node().label())
        .filter(|label| label.starts_with("Task "))
        .take(8)
        .collect()
}

fn launch(app_data: &Path) -> Ui {
    let system = FakeSystem::new(Platform::current());
    system.set_now(NOW);
    let mut app = App::launch_with(app_data, system);
    app.set_web_client(std::sync::Arc::new(app_core::web_client::OfflineWebClient));
    app.set_ai_suggestions_auto(false);
    test_window(app, Platform::current(), FakePicker::default(), ())
}

/// Whether to time `part`: all of them, or those `NOURA_SPEED_ONLY` names.
fn wants(part: &str) -> bool {
    std::env::var("NOURA_SPEED_ONLY").map_or(true, |only| only.split(',').any(|name| name == part))
}

fn launches(report: &mut Report, app_data: &Path) {
    // Starting, with the index built. The first launch builds it.
    for time in 0..5 {
        let start = Instant::now();
        let mut ui = launch(app_data);
        let mut longest = Duration::ZERO;
        let (mut tree, mut pages) = (false, false);
        while !(tree && pages) {
            let frame = Instant::now();
            ui.step();
            longest = longest.max(frame.elapsed());
            let shown = start.elapsed();
            if !tree && has(&ui, Role::TreeItem, "Short") {
                tree = true;
                let name = if time == 0 {
                    "first launch, files show"
                } else {
                    "launch, files show"
                };
                report.add(name, shown, longest);
            }
            if !pages
                && ui
                    .query_by_role_and_label(Role::Navigation, "Pages")
                    .is_some_and(|pages| {
                        ["Tasks", "Projects", "Calendar"]
                            .iter()
                            .all(|page| pages.query_by_role_and_label(Role::Link, page).is_some())
                    })
            {
                pages = true;
                let name = if time == 0 {
                    "first launch, plugins show"
                } else {
                    "launch, plugins show"
                };
                report.add(name, shown, longest);
            }
            assert!(shown < Duration::from_secs(300));
        }
        settle(&mut ui);
    }
}

fn pages(report: &mut Report, ui: &mut Ui) {
    for time in 0..times() {
        for (page, role, label) in [
            ("Tasks", Role::ListBox, "Views"),
            ("Projects", Role::RadioButton, "Board"),
            ("Calendar", Role::Button, "Next month"),
            ("Files", Role::TreeItem, "Short"),
        ] {
            if time == 0 {
                // The first visit draws the page for the first time.
                report.time(
                    &format!("first open {page}"),
                    ui,
                    |ui| rail(ui, page),
                    |ui| has(ui, role, label),
                );
            } else {
                report.time(
                    &format!("open {page}"),
                    ui,
                    |ui| rail(ui, page),
                    |ui| has(ui, role, label),
                );
            }
        }
    }
}

fn tasks(report: &mut Report, ui: &mut Ui) {
    rail(ui, "Tasks");
    settle(ui);
    for _ in 0..times() {
        for view in [
            "Completed",
            "All",
            "Completed",
            "Today",
            "Completed",
            "Next 7 days",
        ] {
            let before = first_rows(ui);
            let choose = |ui: &mut Ui| {
                ui.get_by_role_and_label(Role::ListBox, "Views")
                    .get_by_role_and_label(Role::ListBoxOption, view)
                    .click();
            };
            report.time(&format!("Tasks: {view}"), ui, choose, |ui| {
                chosen(ui, view) && first_rows(ui) != before
            });
        }
    }
    ui.get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    settle(ui);
    for _ in 0..times() {
        let label = ui
            .query_all_by_role(Role::CheckBox)
            .filter(|row| row.accesskit_node().toggled() == Some(egui::accesskit::Toggled::False))
            .filter_map(|row| row.accesskit_node().label())
            .find(|label| label.starts_with("Task "))
            .expect("a task shows");
        let done = |ui: &Ui| {
            ui.query_by_role_and_label(Role::CheckBox, &label)
                .is_none_or(|row| {
                    row.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
                })
        };
        let tick = |ui: &mut Ui| ui.get_by_role_and_label(Role::CheckBox, &label).click();
        report.time("Tasks: tick, box shows", ui, tick, done);
    }
}

/// Type `text` over what the field `label` holds, and stay in it.
fn type_over(ui: &mut Ui, role: Role, label: &str, text: &str) {
    ui.get_by_role_and_label(role, label).focus();
    ui.step();
    ui.key_press_modifiers(Modifiers::COMMAND, Key::A);
    ui.event(Event::Text(text.to_owned()));
    ui.step();
}

/// The files of the workspace whose names start with `name`.
fn file_of(root: &Path, name: &str) -> std::path::PathBuf {
    let number: usize = name[name.len() - 5..].trim().parse().unwrap();
    if name.starts_with("Task") {
        root.join(format!("Tasks/T{:02}/{name}.md", number % 60))
    } else {
        root.join(format!("Events/{name}.md"))
    }
}

/// Text you leave in a task and in an event: until its file holds it, until
/// the plugin does the next thing you ask, and for fields left in a row.
fn editing(report: &mut Report, ui: &mut Ui) {
    let root = ROOT.get().unwrap().clone();
    let holds = |path: &Path, text: &str| {
        std::fs::read_to_string(path).is_ok_and(|file| file.contains(text))
    };
    // Two tasks that stay at the top of the list as they change, and an event
    // on a day without others.
    for (number, due) in [(90_000, "2020-01-01"), (90_001, "2020-01-02")] {
        let text = head("task", number, &format!("status: todo\ndue: {due}\n")) + "Notes.\n";
        write(
            &root,
            &format!("Tasks/T{:02}/Task {number}.md", number % 60),
            &text,
        );
    }
    let times_of = "start: 2026-10-30T14:00:00Z\nend: 2026-10-30T15:00:00Z\n";
    write(
        &root,
        "Events/Event alone.md",
        &head("event", 90_000, times_of),
    );
    rail(ui, "Tasks");
    settle(ui);
    ui.get_by_role_and_label(Role::ListBox, "Views")
        .get_by_role_and_label(Role::ListBoxOption, "All")
        .click();
    crate::support::wait_until(ui, |ui| {
        first_rows(ui)
            .first()
            .is_some_and(|row| row.starts_with("Task 90000"))
    });
    settle(ui);
    let rows = first_rows(ui);
    let row = |ui: &Ui, name: &str| {
        ui.query_all_by_role(Role::ListBoxOption)
            .find(|row| row.accesskit_node().label().as_deref() == Some(name))
            .unwrap()
            .click();
    };
    println!("rows {rows:?}");
    let multi = Role::MultilineTextInput;
    let (one_row, two_row) = (rows[0].clone(), rows[1].clone());
    let name = |row: &str| row.split(',').next().unwrap().to_owned();
    let (one, two) = (name(&one_row), name(&two_row));
    row(ui, &one_row);
    settle(ui);
    let path = file_of(&root, &one);
    for time in 0..times() {
        let text = format!("Typed {time}.");
        type_over(ui, multi, "Description", &text);
        report.time(
            "Tasks: leave Description, saved",
            ui,
            |ui| ui.key_press(Key::Tab),
            |_| holds(&path, &text),
        );
        // The next thing you do, right after.
        let text = format!("Typed again {time}.");
        type_over(ui, multi, "Description", &text);
        report.time(
            "Tasks: leave Description for another task, it opens",
            ui,
            |ui| row(ui, &two_row),
            |ui| {
                ui.query_by_role_and_label(Role::TextInput, "Title")
                    .and_then(|title| title.value())
                    == Some(two.clone())
            },
        );
        assert!(holds(&path, &text));
        row(ui, &one_row);
        settle(ui);
        // Keys in the next field while the text saves.
        type_over(ui, multi, "Description", &format!("Typed more {time}."));
        ui.key_press(Key::Tab);
        for key in ["a", "b", "c", "d", "e", "f"] {
            ui.event(Event::Text(key.to_owned()));
            let frame = Instant::now();
            ui.step();
            let frame = frame.elapsed();
            report.add("Tasks: a key in the next field", frame, frame);
        }
        ui.key_press_modifiers(Modifiers::COMMAND, Key::A);
        ui.key_press(Key::Delete);
        settle(ui);
        // Fields left one after another.
        let last = format!("Last {time}.");
        type_over(ui, multi, "Description", &format!("First {time}."));
        report.time(
            "Tasks: four fields in a row, all saved",
            ui,
            |ui| {
                for text in ["Second.", "Third.", last.as_str()] {
                    ui.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
                    ui.step();
                    type_over(ui, multi, "Description", text);
                }
                ui.key_press(Key::Tab);
            },
            |_| holds(&path, &last),
        );
    }
    for time in 0..times() {
        let name = if time % 2 == 0 {
            format!("Task b{}", &one[one.len() - 5..])
        } else {
            one.clone()
        };
        type_over(ui, Role::TextInput, "Title", &name);
        let path = path.with_file_name(format!("{name}.md"));
        report.time(
            "Tasks: leave Title, renamed",
            ui,
            |ui| ui.key_press(Key::Tab),
            |_| path.exists(),
        );
    }

    rail(ui, "Calendar");
    settle(ui);
    let entry = ui
        .query_all_by_label_contains("Event alone")
        .find_map(|entry| {
            let label = entry.accesskit_node().label()?;
            label.starts_with("Event alone").then_some(label)
        })
        .unwrap();
    println!("entry {entry}");
    let open = |ui: &mut Ui, entry: &str| {
        let shown = |ui: &Ui| has(ui, Role::MultilineTextInput, "Notes");
        if !shown(ui) {
            ui.query_all_by_label(entry).next().unwrap().scroll_to_me();
            settle(ui);
            ui.query_all_by_label(entry).next().unwrap().click();
            crate::support::wait_until(ui, shown);
        }
    };
    open(ui, &entry);
    let name = entry.split(',').next().unwrap().to_owned();
    let path = root.join(format!("Events/{name}.md"));
    for time in 0..times() {
        let text = format!("Typed {time}.");
        open(ui, &entry);
        type_over(ui, multi, "Notes", &text);
        report.time(
            "Calendar: leave Notes, saved",
            ui,
            |ui| ui.key_press(Key::Tab),
            |_| holds(&path, &text),
        );
    }
    for time in 0..times() {
        let name = if time % 2 == 0 {
            format!("{name}b")
        } else {
            name.clone()
        };
        type_over(ui, Role::TextInput, "Title", &name);
        let path = path.with_file_name(format!("{name}.md"));
        report.time(
            "Calendar: leave Title, renamed",
            ui,
            |ui| ui.key_press(Key::Tab),
            |_| path.exists(),
        );
    }
}

fn projects(report: &mut Report, ui: &mut Ui) {
    rail(ui, "Projects");
    settle(ui);
    for _ in 0..times() {
        for view in ["List", "Board"] {
            let choose = |ui: &mut Ui| ui.get_by_role_and_label(Role::RadioButton, view).click();
            report.time(&format!("Projects: {view}"), ui, choose, |ui| {
                (view == "Board") == has(ui, Role::List, "To do")
            });
        }
    }
}

fn calendar(report: &mut Report, ui: &mut Ui) {
    rail(ui, "Calendar");
    settle(ui);
    for _ in 0..times() {
        for (button, month) in [
            ("Next month", "November 2026"),
            ("Previous month", "October 2026"),
        ] {
            let press = |ui: &mut Ui| ui.get_by_role_and_label(Role::Button, button).click();
            report.time("Calendar: another month", ui, press, |ui| {
                ui.query_all_by_label_contains(month).next().is_some()
            });
        }
    }
}

fn notes(report: &mut Report, ui: &mut Ui) {
    rail(ui, "Files");
    settle(ui);
    for time in 0..times() {
        for name in ["Short", "Other", "Long"] {
            let open = |ui: &mut Ui| ui.get_by_role_and_label(Role::TreeItem, name).click();
            let text = match name {
                "Short" => "A short note.",
                "Other" => "Another short note.",
                _ => "",
            };
            let name = if name == "Long" {
                "open a 1 MB note"
            } else {
                "open a short note"
            };
            let name = if time == 0 {
                format!("first {name}")
            } else {
                name.to_owned()
            };
            report.time(&name, ui, open, |ui| {
                ui.query_by_role_and_label(Role::MultilineTextInput, "Note text")
                    .and_then(|note| note.value())
                    .is_some_and(|value| {
                        if text.is_empty() {
                            value.len() > 500
                        } else {
                            value.starts_with(text)
                        }
                    })
            });
        }
    }
}

fn typing(report: &mut Report, ui: &mut Ui) {
    rail(ui, "Files");
    settle(ui);
    // Typing in the note opened last, the long one, with saves on the way,
    // then in a short one.
    for (name, note) in [
        ("typing, 1 MB note", "Long"),
        ("typing, short note", "Short"),
    ] {
        ui.get_by_role_and_label(Role::TreeItem, note).click();
        settle(ui);
        ui.get_by_role_and_label(Role::MultilineTextInput, "Note text")
            .focus();
        settle(ui);
        for key in 0..150 {
            let text = if key % 6 == 5 { " " } else { "a" };
            let start = Instant::now();
            ui.event(Event::Text(text.to_owned()));
            ui.step();
            let frame = start.elapsed();
            report.add(name, frame, frame);
            // At ten keys a second, the frames in between draw too.
            let mut between = Duration::ZERO;
            while start.elapsed() < Duration::from_millis(60) {
                let frame = Instant::now();
                ui.step();
                between = between.max(frame.elapsed());
                std::thread::sleep(Duration::from_millis(8));
            }
            report.add(&format!("{name}, frames between keys"), between, between);
        }
        settle(ui);
    }
}

fn search(report: &mut Report, ui: &mut Ui) {
    for _ in 0..times() {
        let open = |ui: &mut Ui| ui.get_by_role_and_label(Role::Button, "Search").click();
        report.time("Search: opens", ui, open, |ui| {
            has(ui, Role::TextInput, "Search")
        });
        for letters in ["n", "o", "t", "e", " 00", "17"] {
            let typing = |ui: &mut Ui| ui.event(Event::Text(letters.to_owned()));
            // The rows for these letters, once no search runs.
            report.time("Search: results after a key", ui, typing, |ui| {
                !ui.state().app().is_busy()
                    && ui.query_by_label("Searching\u{2026}").is_none()
                    && ui.query_all_by_role(Role::ListBoxOption).next().is_some()
            });
        }
        ui.key_press_modifiers(Modifiers::NONE, Key::Escape);
        settle(ui);
    }
}

fn folders(report: &mut Report, ui: &mut Ui) {
    for _ in 0..times() {
        for name in ["Notes", "Notes"] {
            let toggle = |ui: &mut Ui| {
                let row = ui.get_by_role_and_label(Role::TreeItem, name);
                row.focus();
                let open = row.accesskit_node().data().is_expanded() == Some(true);
                ui.key_press(if open {
                    Key::ArrowLeft
                } else {
                    Key::ArrowRight
                });
            };
            let shown = has(ui, Role::TreeItem, "A00");
            report.time("open or close a folder", ui, toggle, |ui| {
                has(ui, Role::TreeItem, "A00") != shown
            });
        }
    }
}

fn settings(report: &mut Report, ui: &mut Ui) {
    for _ in 0..times() {
        let open = |ui: &mut Ui| ui.get_by_role_and_label(Role::Button, "Settings").click();
        report.time("Settings opens", ui, open, |ui| {
            ui.query_all_by_label("Appearance").next().is_some()
        });
        ui.key_press_modifiers(Modifiers::NONE, Key::Escape);
        settle(ui);
    }
}

#[test]
#[ignore = "a timing report, for release builds on a quiet computer"]
fn what_you_do_shows_in_time() {
    app_core::limit_watch_start_wait();
    let files = std::env::var("NOURA_SPEED_FILES")
        .ok()
        .and_then(|files| files.parse().ok())
        .unwrap_or(4_700);
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    ROOT.set(folder.clone()).unwrap();
    fill(&folder, files);
    let shipped = &[TASKS, PROJECTS, CALENDAR, CHAT, ORBS];
    if plugins::install_shipped(app_data.path(), parent.path(), shipped, true).is_none() {
        return;
    }
    let mut report = Report(Vec::new());

    if wants("launches") {
        launches(&mut report, app_data.path());
    }
    let mut ui = launch(app_data.path());
    settle(&mut ui);
    let ui = &mut ui;
    type Part = fn(&mut Report, &mut Ui);
    let parts: [(&str, Part); 10] = [
        ("editing", editing),
        ("pages", pages),
        ("tasks", tasks),
        ("projects", projects),
        ("calendar", calendar),
        ("notes", notes),
        ("typing", typing),
        ("search", search),
        ("folders", folders),
        ("settings", settings),
    ];
    for (name, part) in parts {
        if wants(name) {
            part(&mut report, ui);
        }
    }
    report.print();
}
