//! The Inbox page through AccessKit: where it sits, what it shows in what
//! order, its labels and its keyboard path.

use crate::support;
use std::{path::Path, sync::Arc};

use app_core::{App, Platform};
use egui::{Key, Modifiers, PointerButton, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use support::{FakePicker, FakeSystem, create_workspace, harness_on, settle};

type Ui = Harness<'static, app_ui::NouraUi>;

struct Opened {
    harness: Ui,
    system: Arc<FakeSystem>,
    /// The app data and the workspace's parent folder, which last as long
    /// as the test binds them.
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// A workspace named Garden holding `files`, opened at launch after
/// `register` adds test pages and Inbox sections.
fn opened(files: &[(&str, &str)], register: impl FnOnce(&mut App)) -> Opened {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);
    for (relative, text) in files {
        write(&folder, relative, text);
    }
    let system = FakeSystem::new(Platform::current());
    let mut harness = harness_on(
        app_data.path(),
        FakePicker::default(),
        system.clone(),
        register,
    );
    settle(&mut harness);
    Opened {
        harness,
        system,
        _folders: (app_data, parent),
    }
}

fn write(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A plugin page and its Inbox section, which shows `lines`.
fn plugin(app: &mut App, id: &str, page: &str, title: &str, lines: &[&str]) {
    let page_id = format!("test-{id}");
    app.register_page(&page_id, page);
    let lines = lines.iter().map(|line| (*line).to_owned()).collect();
    app.add_inbox_section(id, Some(&page_id), title, Ok(lines));
}

fn rail_page<'a>(harness: &'a Ui, title: &'a str) -> egui_kittest::Node<'a> {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, title)
}

/// The rail's page titles, top to bottom.
fn rail(harness: &Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_all_by_role(Role::Link)
        .filter_map(|link| link.accesskit_node().label())
        .collect()
}

fn open_inbox(harness: &mut Ui) {
    rail_page(harness, "Files").click();
    harness.run();
}

fn document(harness: &Ui) -> egui_kittest::Node<'_> {
    harness.get_by_role_and_label(Role::Region, "Document")
}

/// The Inbox's headings, top to bottom.
fn headings(harness: &Ui) -> Vec<String> {
    document(harness)
        .get_all_by_role(Role::Heading)
        .filter_map(|heading| heading.accesskit_node().label())
        .collect()
}

/// The labels of the Inbox's links, top to bottom.
fn links(harness: &Ui) -> Vec<String> {
    document(harness)
        .get_all_by_role(Role::Link)
        .filter_map(|link| link.accesskit_node().label())
        .collect()
}

/// Each tab's label, left to right.
fn tabs(harness: &Ui) -> Vec<String> {
    harness
        .query_by_role_and_label(Role::TabList, "Tabs")
        .map(|list| {
            list.get_all_by_role(Role::Tab)
                .filter_map(|tab| tab.accesskit_node().label())
                .collect()
        })
        .unwrap_or_default()
}

fn selected_tab(harness: &Ui) -> Option<String> {
    harness
        .get_all_by_role(Role::Tab)
        .find(|tab| tab.accesskit_node().is_selected() == Some(true))
        .and_then(|tab| tab.accesskit_node().label())
}

/// Every switch, checkbox and radio button in every Settings section.
fn settings_switches(harness: &mut Ui) -> Vec<String> {
    harness
        .get_by_role_and_label(Role::Button, "Settings")
        .click();
    harness.run();
    let sections: Vec<String> = harness
        .get_by_role_and_label(Role::Navigation, "Settings sections")
        .get_all_by_role(Role::Button)
        .filter_map(|button| button.accesskit_node().label())
        .collect();
    let mut switches = Vec::new();
    for section in sections {
        harness
            .get_by_role_and_label(Role::Navigation, "Settings sections")
            .get_by_role_and_label(Role::Button, &section)
            .click_accesskit();
        harness.run();
        switches.extend(
            harness
                .get_by_role_and_label(Role::Dialog, "Settings")
                .query_all(By::new().predicate(|node| {
                    matches!(
                        node.role(),
                        Role::Switch | Role::CheckBox | Role::RadioButton
                    )
                }))
                .filter_map(|node| node.accesskit_node().label()),
        );
    }
    switches
}

#[test]
fn the_inbox_is_in_the_rail_whatever_plugins_are_on_and_has_no_switch_to_turn_it_off() {
    type Plugins = fn(&mut App);
    let combinations: [(Plugins, &[&str]); 4] = [
        (|_| {}, &["Files"]),
        (
            |app| plugin(app, "tasks", "Tasks", "Due today", &[]),
            &["Files", "Tasks"],
        ),
        (
            |app| plugin(app, "calendar", "Calendar", "Next 7 days", &[]),
            &["Files", "Calendar"],
        ),
        (
            |app| {
                plugin(app, "tasks", "Tasks", "Due today", &[]);
                plugin(app, "calendar", "Calendar", "Next 7 days", &[]);
            },
            &["Files", "Tasks", "Calendar"],
        ),
    ];

    for (plugins, expected) in combinations {
        let Opened {
            mut harness,
            _folders,
            ..
        } = opened(&[], plugins);

        assert_eq!(rail(&harness), expected);
        open_inbox(&mut harness);
        assert_eq!(headings(&harness), ["Files"]);
        let switches = settings_switches(&mut harness);
        assert!(
            !switches.iter().any(|label| label.contains("Inbox")),
            "{switches:?}"
        );
    }
}

#[test]
fn the_inbox_shows_needs_attention_and_recent_without_greeting_or_plugin_sections() {
    let Opened {
        mut harness,
        system,
        _folders,
    } = opened(
        &[
            ("Plan.md", "# Plan\n"),
            ("Broken.md", "---\nid: [broken\n---\n"),
        ],
        |app| plugin(app, "tasks", "Tasks", "Due today", &["Water the plants"]),
    );

    open_inbox(&mut harness);

    assert_eq!(headings(&harness), ["Files", "Needs attention", "Today"]);
    assert!(
        document(&harness)
            .query_by_label("Water the plants")
            .is_none()
    );
    assert!(document(&harness).query_by_label("Due today").is_none());

    system.set_hour(4);
    harness.run();
    assert_eq!(headings(&harness), ["Files", "Needs attention", "Today"]);
    system.set_hour(20);
    harness.run();
    assert_eq!(headings(&harness), ["Files", "Needs attention", "Today"]);
}

#[test]
fn recent_opens_a_note_on_click_or_enter_as_the_file_tree_does() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(
        &[("Ideas/Apples.md", "# Apples\n"), ("Pears.md", "# Pears\n")],
        |_| {},
    );
    open_inbox(&mut harness);
    assert_eq!(headings(&harness), ["Files", "Today"]);

    document(&harness)
        .get_by_role_and_label(Role::Link, "Apples")
        .click();
    harness.run();
    assert_eq!(tabs(&harness), ["Apples (preview)"]);
    assert_eq!(note_text(&harness), "# Apples\n");

    open_inbox(&mut harness);
    document(&harness)
        .get_by_role_and_label(Role::Link, "Pears")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(tabs(&harness), ["Pears (preview)"]);
    assert_eq!(selected_tab(&harness).as_deref(), Some("Pears (preview)"));
    assert_eq!(note_text(&harness), "# Pears\n");
}

/// The text the open note shows.
fn note_text(harness: &Ui) -> String {
    harness
        .get_by_role_and_label(Role::MultilineTextInput, "Note text")
        .value()
        .expect("the note reports its text")
}

/// Cmd-click (Ctrl-click on Windows and Linux) or a middle-click keeps a
/// tab, as in the file tree.
#[test]
fn cmd_click_or_a_middle_click_on_a_recent_note_keeps_its_tab() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(
        &[("Ideas/Apples.md", "# Apples\n"), ("Pears.md", "# Pears\n")],
        |_| {},
    );
    open_inbox(&mut harness);

    document(&harness)
        .get_by_role_and_label(Role::Link, "Apples")
        .click_modifiers(Modifiers::COMMAND);
    harness.run();
    assert!(tabs(&harness).contains(&"Apples".to_owned()));
    assert_eq!(selected_tab(&harness).as_deref(), Some("Apples"));

    open_inbox(&mut harness);
    document(&harness)
        .get_by_role_and_label(Role::Link, "Pears")
        .click_button(PointerButton::Middle);
    harness.run();
    assert!(tabs(&harness).contains(&"Pears".to_owned()));
    assert_eq!(selected_tab(&harness).as_deref(), Some("Pears"));
    assert!(tabs(&harness).contains(&"Apples".to_owned()));
}

/// Two notes with the same name show their paths, so their links don't
/// read the same.
#[test]
fn recent_notes_that_share_a_title_show_their_paths() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(
        &[("Plan.md", "# Plan\n"), ("Ideas/Plan.md", "# Plan\n")],
        |_| {},
    );
    open_inbox(&mut harness);

    let mut shown = links(&harness);
    shown.sort();
    assert_eq!(shown, ["Plan, Ideas/Plan.md", "Plan, Plan.md"]);
    assert!(document(&harness).query_by_label("Ideas/Plan.md").is_some());

    document(&harness)
        .get_by_role_and_label(Role::Link, "Plan, Ideas/Plan.md")
        .click();
    harness.run();
    assert_eq!(tabs(&harness), ["Plan (preview)"]);
}

#[test]
fn an_empty_workspace_says_it_has_no_notes_yet() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(&[], |_| {});

    open_inbox(&mut harness);

    assert_eq!(headings(&harness), ["Files"]);
    assert!(document(&harness).query_by_label("No notes yet.").is_some());
    assert!(
        document(&harness)
            .query_by_label("Create a note to get started.")
            .is_some()
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());
}

#[test]
fn files_page_header_new_note_button_creates_and_opens_a_note() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(&[], |_| {});

    open_inbox(&mut harness);
    assert_eq!(headings(&harness), ["Files"]);
    let doc = document(&harness);
    let new_note = doc.get_by_role_and_label(Role::Button, "New note");
    // Top margin (12 px) + centered 28 px button inside 36 px header row (4 px).
    assert_eq!(new_note.rect().top(), doc.rect().top() + 16.0);
    assert_eq!(new_note.rect().height(), 28.0);
    new_note.click();
    harness.run();

    assert_eq!(tabs(&harness), ["Files (preview)", "Untitled"]);
    assert_eq!(selected_tab(&harness).as_deref(), Some("Untitled"));
}

#[test]
fn gallery_groups_recent_notes_by_time_bucket() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);

    let touch = |relative: &str, text: &str, rfc3339: &str| {
        write(&folder, relative, text);
        let ts: jiff::Timestamp = rfc3339.parse().unwrap();
        let moment = std::time::SystemTime::UNIX_EPOCH
            + std::time::Duration::from_secs(u64::try_from(ts.as_second()).unwrap());
        std::fs::File::options()
            .write(true)
            .open(folder.join(relative))
            .unwrap()
            .set_modified(moment)
            .unwrap();
    };
    touch(
        "Evening.md",
        "Wrap up notes for the day.\n",
        "2026-12-18T17:15:00Z",
    );
    touch(
        "Morning.md",
        "# Morning\n\nFresh coffee and **notes**.\n",
        "2026-12-18T16:30:00Z",
    );
    touch(
        "Daily/Recap.md",
        "Yesterday recap.\n",
        "2026-12-17T16:00:00Z",
    );
    touch(
        "Work/Q4/Sprint.md",
        "- Shipped gallery\n",
        "2026-12-14T16:00:00Z",
    );
    touch("Checkin.md", "Monthly review.\n", "2026-12-01T16:00:00Z");
    touch(
        "Archive/Autumn.md",
        "October journal.\n",
        "2026-10-12T16:00:00Z",
    );
    touch(
        "Archive/Old.md",
        "From last year.\n",
        "2025-08-03T16:00:00Z",
    );

    let system = FakeSystem::new(Platform::current());
    system.set_now("2026-12-18T18:00:00Z");
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |_| {});
    settle(&mut harness);
    open_inbox(&mut harness);

    assert_eq!(
        headings(&harness),
        [
            "Files",
            "Today",
            "Yesterday",
            "Previous 7 Days",
            "Previous 30 Days",
            "October",
            "2025",
        ]
    );
    assert_eq!(
        links(&harness),
        [
            "Evening", "Morning", "Recap", "Sprint", "Checkin", "Autumn", "Old"
        ]
    );
    // Two cards in Today lay out side by side in the multi-column grid.
    let evening_rect = document(&harness)
        .get_by_role_and_label(Role::Link, "Evening")
        .rect();
    let morning_rect = document(&harness)
        .get_by_role_and_label(Role::Link, "Morning")
        .rect();
    assert_eq!(evening_rect.top(), morning_rect.top());
    assert!(evening_rect.right() < morning_rect.left());
    assert_eq!(
        document(&harness)
            .get_by_role_and_label(Role::Link, "Sprint")
            .accesskit_node()
            .description()
            .as_deref(),
        Some("Work/Q4/Sprint.md")
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    document(&harness)
        .get_by_role_and_label(Role::Link, "Recap")
        .click();
    harness.run();
    assert_eq!(tabs(&harness), ["Recap (preview)"]);
    assert_eq!(note_text(&harness), "Yesterday recap.\n");
}

#[test]
fn gallery_shows_pdfs_documents_and_presentations_alongside_markdown_notes() {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("Garden");
    create_workspace(app_data.path(), &folder);

    let touch = |relative: &str, bytes: &[u8], rfc3339: &str| {
        let path = folder.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        let ts: jiff::Timestamp = rfc3339.parse().unwrap();
        let moment = std::time::SystemTime::UNIX_EPOCH
            + std::time::Duration::from_secs(u64::try_from(ts.as_second()).unwrap());
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(moment)
            .unwrap();
    };
    touch(
        "Docs/Proposal.docx",
        b"PK\x03\x04docx",
        "2026-12-18T17:40:00Z",
    );
    touch(
        "Slides/Deck.pptx",
        b"PK\x03\x04pptx",
        "2026-12-18T17:30:00Z",
    );
    touch("Docs/Report.pdf", b"%PDF-1.7\n", "2026-12-18T17:20:00Z");
    touch(
        "Notes/Plan.md",
        b"# Plan\n\nShip the gallery.\n",
        "2026-12-18T17:10:00Z",
    );

    let system = FakeSystem::new(Platform::current());
    system.set_now("2026-12-18T18:00:00Z");
    let mut harness = harness_on(app_data.path(), FakePicker::default(), system, |_| {});
    settle(&mut harness);
    open_inbox(&mut harness);

    assert_eq!(headings(&harness), ["Files", "Today"]);
    assert_eq!(
        links(&harness),
        ["Proposal.docx", "Deck.pptx", "Report.pdf", "Plan"]
    );
    assert_eq!(
        document(&harness)
            .get_by_role_and_label(Role::Link, "Report.pdf")
            .accesskit_node()
            .description()
            .as_deref(),
        Some("Docs/Report.pdf")
    );
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Clicking a PDF card opens it in a preview tab.
    document(&harness)
        .get_by_role_and_label(Role::Link, "Report.pdf")
        .click();
    harness.run();
    assert_eq!(tabs(&harness), ["Report.pdf (preview)"]);
}

#[test]
fn plugin_inbox_sections_do_not_render_on_the_files_home_page() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(&[("Plan.md", "# Plan\n")], |app| {
        app.register_page("test-tasks", "Tasks");
        app.add_inbox_section(
            "tasks",
            Some("test-tasks"),
            "Due today",
            Err("Tasks stopped responding.".to_owned()),
        );
        plugin(
            app,
            "calendar",
            "Calendar",
            "Next 7 days",
            &["Dentist on Thursday"],
        );
    });

    open_inbox(&mut harness);

    assert_eq!(headings(&harness), ["Files", "Today"]);
    assert!(
        document(&harness)
            .query_by_role_and_label(Role::Alert, "Tasks stopped responding.")
            .is_none()
    );
    assert!(
        document(&harness)
            .query_by_label("Dentist on Thursday")
            .is_none()
    );
    assert_eq!(links(&harness), ["Plan"]);
}

const BROKEN: &str = "---\nid: [broken\n---\n";
const COPY: &str = "---\nid: note_01k00000000000000000000030\ntype: note\n---\n\nA copy.\n";
const CALL: &str = "---\nid: task_01k00000000000000000000003\ntype: task\nstatus: todo\n\
                    project: project_01k00000000000000000000099\n---\n\nCall.\n";

#[test]
fn problems_and_links_carry_labels_that_name_their_files_and_the_keyboard_reaches_each_link() {
    let Opened {
        mut harness,
        _folders,
        ..
    } = opened(
        &[
            ("Notes/broken.md", BROKEN),
            ("Notes/dup-a.md", COPY),
            ("Notes/dup-b.md", COPY),
            ("Tasks/call.md", CALL),
        ],
        |app| plugin(app, "tasks", "Tasks", "Due today", &["Water the plants"]),
    );
    open_inbox(&mut harness);

    let problems: Vec<String> = document(&harness)
        .get_by_role_and_label(Role::List, "Needs attention")
        .get_all_by_role(Role::ListItem)
        .filter_map(|item| item.accesskit_node().label())
        .collect();
    assert_eq!(
        problems,
        [
            "Tasks/call.md links to an object that no longer exists.",
            "Notes/dup-a.md and Notes/dup-b.md use the same ID. Remove the id line from the copy.",
            "Noura can't read the properties at the top of Notes/broken.md.",
        ]
    );
    let expected = [
        "Open Tasks/call.md",
        "Open Notes/dup-a.md",
        "Open Notes/dup-b.md",
        "Open Notes/broken.md",
        "broken",
        "dup-a",
        "dup-b",
    ];
    let mut shown = links(&harness);
    // Recent lists the notes newest first; the files were written so
    // quickly that their order is the file system's.
    shown[4..].sort();
    assert_eq!(shown, expected);
    assert_eq!(harness.unnamed_widgets(), Vec::<String>::new());

    // Tab walks the links in order, from the first.
    document(&harness)
        .get_by_role_and_label(Role::Link, "Open Tasks/call.md")
        .focus();
    harness.run();
    let mut reached = Vec::new();
    for _ in 0..expected.len() {
        let focused = document(&harness)
            .get_all_by_role(Role::Link)
            .find(|link| link.is_focused())
            .and_then(|link| link.accesskit_node().label());
        reached.extend(focused);
        harness.key_press(Key::Tab);
        harness.run();
    }
    reached[4..].sort();
    assert_eq!(reached, expected);

    // Enter follows the focused link.
    document(&harness)
        .get_by_role_and_label(Role::Link, "Open Notes/broken.md")
        .focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(selected_tab(&harness).as_deref(), Some("broken (preview)"));
}

#[test]
fn waiting_for_you_shows_each_question_with_its_choices_above_needs_attention() {
    let Opened {
        mut harness,
        system,
        _folders,
    } = opened(&[("Broken.md", "---\nid: [broken\n---\n")], |_| {});
    system.set_now("2026-11-16T14:06:00Z");
    harness
        .state_mut()
        .app_mut()
        .add_ai_question(app_core::AiQuestion {
            run: "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b".to_owned(),
            chat: "chat_01jd8x3k9q2m7v4c6b1n0p5r8c".to_owned(),
            orb_id: "orb_00000000000000000000000000".to_owned(),
            orb: "Noura".to_owned(),
            run_title: "Trip".to_owned(),
            question: "Which month?".to_owned(),
            choices: vec!["May".to_owned(), "June".to_owned()],
            since: "2026-11-16T14:00:00Z".parse().unwrap(),
        });
    open_inbox(&mut harness);

    assert_eq!(
        headings(&harness),
        ["Files", "Waiting for you", "Needs attention", "Today"]
    );
    let list = document(&harness).get_by_role_and_label(Role::List, "Waiting for you");
    let item = list.get_by_role_and_label(Role::Group, "Which month?, Noura");
    assert!(item.query_by_label("Noura · Trip · 6 min").is_some());
    let buttons: Vec<String> = item
        .get_all_by_role(Role::Button)
        .filter_map(|button| button.accesskit_node().label())
        .collect();
    assert_eq!(buttons, ["May", "June", "Reply"]);

    // A choice answers the question. This run's record is gone, as after
    // an answer on another device, so the answer doesn't go out and the
    // question leaves the list.
    item.get_by_role_and_label(Role::Button, "June").click();
    harness.run();
    settle(&mut harness);
    assert!(
        document(&harness)
            .query_by_role_and_label(Role::List, "Waiting for you")
            .is_none()
    );
    assert!(harness.state().app().ai_waiting_questions().is_empty());
    assert_eq!(
        harness
            .state()
            .app()
            .notice()
            .map(|notice| notice.title.as_str()),
        Some("Answer not sent")
    );
}
