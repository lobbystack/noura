//! Seam 3: UI as data. A view is a flat node list linked by index, which
//! the host checks before anything draws it, and events go back to the
//! plugin by node ID: presses, selections, header presses, menu choices,
//! and input changes and form submits with typed values. A virtual list's
//! rows come from the plugin as Noura asks for them.

use crate::support;
use plugin_host::{
    Activity, ActivityState, Avatar, ButtonIcon, CalendarMode, Check, Choice, Color, ColumnPress,
    Composer, DatePicker, Drawn, Editable, EditableStyle, EmptyState, Event, Field, Form,
    GroupedPicker, GroupedPickerOption, Heading, HeadingLevel, HostKind, Icon, Input, Item,
    ItemStatus, LinkRow, Message, MessageAuthor, Move, Naming, Node, NodeKind, PickerMark,
    PickerOption, PickerSection, Pill, PluginError, Popover, RunningPlugin, Section, Services,
    SidePanel, Submission, Target, Value, View, ViewKind, ViewNode, VirtualRow, check_rows,
};
use support::plugins;

const VIEWS: [&str; 1] = ["name = \"views\""];

fn leaf(id: &str, kind: ViewKind) -> ViewNode {
    ViewNode {
        id: id.into(),
        icon: None,
        kind,
        children: Vec::new(),
    }
}

#[test]
fn a_flat_node_list_becomes_a_tree_of_panels_text_and_buttons() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    let view = View::from_nodes(instance.render("probe").unwrap()).expect("the view is valid");

    assert_eq!(
        view.root(),
        &ViewNode {
            id: "root".into(),
            icon: None,
            kind: ViewKind::Panel {
                label: Some("Probe".into())
            },
            children: vec![
                leaf("line", ViewKind::Text("Probe is running.".into())),
                leaf(
                    "press",
                    ViewKind::Button {
                        label: "Press".into()
                    }
                ),
            ],
        }
    );
}

#[test]
fn presses_reach_the_plugin_by_node_id() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    instance
        .handle_event("probe", &Event::Pressed("press".into()))
        .expect("the plugin takes the event");

    let nodes = instance.render("events").unwrap();
    assert_eq!(plugins::texts(&nodes), ["probe pressed press"]);
}

#[test]
fn a_node_list_that_breaks_the_rules_is_refused_with_a_reason() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    for (case, reason) in [
        ("out-of-range", "child 5"),
        ("cycle", "cycle"),
        ("unlabeled", "label"),
        ("duplicate-id", "same"),
        ("children-of-text", "holds no other nodes"),
        ("empty", "no nodes"),
    ] {
        let nodes = instance.render(&format!("nodes:{case}")).unwrap();
        let error = View::from_nodes(nodes).expect_err(case);
        assert!(error.to_string().contains(reason), "{case}: {error}");
    }
}

#[test]
fn malformed_lists_tables_forms_and_menus_are_refused_with_a_reason() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    for (case, reason) in [
        (
            "row-cells",
            "The row basil has 3 cells, but its table has 2 columns.",
        ),
        ("unlabeled-input", "The input name has no label."),
        ("empty-menu", "The menu more-menu has no items."),
        ("item-outside-list", "The item north isn't in a list."),
        (
            "panel-in-list",
            "The list beds holds inner, which isn't an item.",
        ),
        (
            "two-menus",
            "The item north holds more than one menu or name field.",
        ),
        (
            "text-in-item",
            "The item north holds note, which isn't a menu or a name field.",
        ),
        (
            "menu-in-panel",
            "The menu loose isn't on an item, a row, a card or a button.",
        ),
        (
            "bad-date",
            "The input sown holds 2026-02-30, which isn't a date in the form YYYY-MM-DD.",
        ),
        (
            "bad-date-time",
            "The input at holds 2026-10-21 09:30, which isn't an RFC 3339 date and time \
             with an offset.",
        ),
        (
            "unknown-choice",
            "The input sun chooses moon, which isn't one of its options.",
        ),
        (
            "choices-on-text",
            "Only a choice input has options, and the input name isn't one.",
        ),
        ("form-in-form", "The form inner sits inside another form."),
        (
            "required-checkbox",
            "The form new-bed requires shaded, which isn't a text input inside it.",
        ),
        (
            "required-elsewhere",
            "The form new-bed requires name, which isn't a text input inside it.",
        ),
        ("no-columns", "The table plants has no columns."),
        ("blank-row", "The row gap has no cell with text."),
        (
            "long-virtual-list",
            "The virtual list seeds holds 1000001 rows; a virtual list holds at most 1000000.",
        ),
    ] {
        let nodes = instance.render(&format!("nodes:{case}")).unwrap();
        let error = View::from_nodes(nodes).expect_err(case);
        assert_eq!(error.to_string(), reason, "{case}");
    }
}

#[test]
fn malformed_boards_are_refused_with_a_reason() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    for (case, reason) in [
        (
            "card-outside-column",
            "The card plan isn't in a board column.",
        ),
        (
            "column-outside-board",
            "The board column todo isn't in a board.",
        ),
        (
            "item-in-board",
            "The board work holds north, which isn't a board column.",
        ),
        (
            "panel-in-column",
            "The board column todo holds inner, which isn't a card.",
        ),
        ("unlabeled-column", "The board column todo has no label."),
        ("unlabeled-card", "The card plan has no label."),
        ("board-without-columns", "The board work has no columns."),
        (
            "card-with-two-menus",
            "The card plan holds more than one menu.",
        ),
    ] {
        let nodes = instance.render(&format!("nodes:{case}")).unwrap();
        let error = View::from_nodes(nodes).expect_err(case);
        assert_eq!(error.to_string(), reason, "{case}");
    }
}

/// The node with `id` in the tree under `node`.
fn find<'a>(node: &'a ViewNode, id: &str) -> Option<&'a ViewNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, id))
}

fn kinds(nodes: &[ViewNode]) -> Vec<(&str, &ViewKind)> {
    nodes
        .iter()
        .map(|node| (node.id.as_str(), &node.kind))
        .collect()
}

fn menu_item(label: &str, enabled: bool) -> ViewKind {
    ViewKind::MenuItem {
        label: label.into(),
        enabled,
    }
}

#[test]
fn lists_with_item_menus_and_menu_buttons_become_a_tree() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&kit, &VIEWS, None);

    let view = View::from_nodes(instance.render("lists").unwrap()).expect("the view is valid");

    let beds = find(view.root(), "beds").unwrap();
    assert_eq!(
        beds.kind,
        ViewKind::List {
            label: "Beds".into(),
            reorder: false,
            selected: None,
            opens_on_click: false,
        }
    );
    let item = |label: &str, detail: Option<&str>| ViewKind::Item {
        label: label.into(),
        detail: detail.map(Into::into),
        checked: None,
        warning: None,
        color: None,
        avatar: None,
        status: None,
    };
    assert_eq!(
        kinds(&beds.children),
        [
            ("north", &item("North bed", Some("Tomatoes"))),
            ("south", &item("South bed", Some("Beans"))),
            ("herbs", &item("Herb spiral", None)),
        ]
    );
    let menu = &beds.children[1].children[0];
    assert_eq!(
        menu.kind,
        ViewKind::Menu {
            label: "Actions for South bed".into()
        }
    );
    assert_eq!(
        kinds(&menu.children),
        [
            ("south-water", &menu_item("Water", true)),
            ("south-gap", &ViewKind::Separator),
            ("south-harvest", &menu_item("Harvest", false)),
            ("south-remove", &menu_item("Remove", true)),
        ]
    );
    let more = find(view.root(), "more").unwrap();
    assert_eq!(
        kinds(&more.children),
        [(
            "more-menu",
            &ViewKind::Menu {
                label: "More actions".into()
            }
        )]
    );
}

#[test]
fn a_table_holds_its_columns_and_one_cell_per_column_in_each_row() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&kit, &VIEWS, None);

    let view = View::from_nodes(instance.render("table").unwrap()).expect("the view is valid");

    let table = find(view.root(), "plants").unwrap();
    let ViewKind::Table { label, columns } = &table.kind else {
        panic!("{:?}", table.kind);
    };
    assert_eq!(label, "Plants");
    let titles: Vec<_> = columns.iter().map(|column| column.title.as_str()).collect();
    assert_eq!(titles, ["Plant", "Bed", "Sown"]);
    let rows: Vec<_> = table
        .children
        .iter()
        .map(|row| match &row.kind {
            ViewKind::Row { cells } => cells.join(" | "),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        rows,
        [
            "Basil | Herb spiral | 2026-04-02",
            "Bean | South bed | 2026-05-01",
            "Tomato | North bed | 2026-03-15",
        ]
    );
}

#[test]
fn malformed_calendar_grids_are_refused_with_a_reason() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    for (case, reason) in [
        (
            "entry-outside-calendar",
            "The entry standup isn't in a calendar.",
        ),
        (
            "item-in-calendar",
            "The calendar schedule holds north, which isn't an entry.",
        ),
        ("unlabeled-calendar", "The calendar schedule has no label."),
        ("untitled-entry", "The entry standup has no title."),
        (
            "bad-calendar-date",
            "The calendar schedule shows 2026-10-32, which isn't a date in the form \
             YYYY-MM-DD.",
        ),
        (
            "bad-entry-start",
            "The entry standup starts at 2026-10-21 09:00, which is neither a date in the \
             form YYYY-MM-DD nor an RFC 3339 date and time with an offset.",
        ),
        (
            "mixed-entry-end",
            "The entry standup ends at 2026-10-22, which doesn't have the form of its start.",
        ),
    ] {
        let nodes = instance.render(&format!("nodes:{case}")).unwrap();
        let error = View::from_nodes(nodes).expect_err(case);
        assert_eq!(error.to_string(), reason, "{case}");
    }
}

#[test]
fn a_calendar_grid_holds_its_mode_its_date_and_its_entries() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&kit, &VIEWS, None);

    let view = View::from_nodes(instance.render("calendar").unwrap()).expect("the view is valid");

    let calendar = find(view.root(), "schedule").unwrap();
    assert_eq!(
        calendar.kind,
        ViewKind::Calendar {
            label: "Schedule".into(),
            mode: CalendarMode::Week,
            date: "2026-10-21".into(),
        }
    );
    let entry = |title: &str, start: &str, end: Option<&str>| ViewKind::Entry {
        title: title.into(),
        start: start.into(),
        end: end.map(Into::into),
        color: None,
        changeable: false,
    };
    assert_eq!(
        kinds(&calendar.children)[..2],
        [
            (
                "retreat",
                &ViewKind::Entry {
                    title: "Retreat".into(),
                    start: "2026-10-19".into(),
                    end: Some("2026-10-22".into()),
                    color: Some(Color::Green),
                    changeable: false,
                }
            ),
            (
                "standup",
                &entry(
                    "Standup",
                    "2026-10-21T09:00:00-04:00",
                    Some("2026-10-21T09:30:00-04:00")
                )
            ),
        ]
    );

    // The plugin's own buttons switch the mode and the period.
    instance
        .handle_event("calendar", &Event::Pressed("month".into()))
        .unwrap();
    instance
        .handle_event("calendar", &Event::Pressed("next".into()))
        .unwrap();
    let view = View::from_nodes(instance.render("calendar").unwrap()).unwrap();
    let ViewKind::Calendar { mode, date, .. } = &find(view.root(), "schedule").unwrap().kind else {
        panic!("not a calendar");
    };
    assert_eq!((*mode, date.as_str()), (CalendarMode::Month, "2026-11-21"));
}

/// The node IDs of each column of the board `work` on the kit's board
/// page, as `column: card card`.
fn board_columns(instance: &RunningPlugin) -> Vec<String> {
    let view = View::from_nodes(instance.render("board").unwrap()).unwrap();
    let board = find(view.root(), "work").unwrap();
    board
        .children
        .iter()
        .map(|column| {
            let cards: Vec<&str> = column
                .children
                .iter()
                .map(|card| card.id.as_str())
                .collect();
            format!("{}: {}", column.id, cards.join(" "))
        })
        .collect()
}

#[test]
fn a_board_holds_labeled_columns_of_labeled_cards_with_menus() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&kit, &VIEWS, None);

    let view = View::from_nodes(instance.render("board").unwrap()).expect("the view is valid");

    let board = find(view.root(), "work").unwrap();
    assert_eq!(
        board.kind,
        ViewKind::Board {
            label: "Work".into()
        }
    );
    let column = |label: &str| ViewKind::BoardColumn {
        label: label.into(),
    };
    assert_eq!(
        kinds(&board.children),
        [
            ("todo", &column("To do")),
            ("doing", &column("Doing")),
            ("done", &column("Done")),
        ]
    );
    let card = &board.children[0].children[0];
    assert_eq!(card.id, "write-report");
    assert_eq!(
        card.kind,
        ViewKind::Card {
            label: "Write report".into(),
            detail: Some("Due Friday".into())
        }
    );
    let menu = &card.children[0];
    assert_eq!(
        menu.kind,
        ViewKind::Menu {
            label: "Move Write report".into()
        }
    );
    assert_eq!(
        kinds(&menu.children),
        [
            ("write-report-to-todo", &menu_item("To do", false)),
            ("write-report-to-doing", &menu_item("Doing", true)),
            ("write-report-to-done", &menu_item("Done", true)),
        ]
    );
    let queue = find(view.root(), "queue").unwrap();
    assert_eq!(
        queue.kind,
        ViewKind::List {
            label: "Queue".into(),
            reorder: true,
            selected: None,
            opens_on_click: false,
        }
    );
}

#[test]
fn a_list_shows_its_selected_item_and_items_carry_checkboxes_and_warnings() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    let view =
        View::from_nodes(instance.render("nodes:checklist").unwrap()).expect("the view is valid");

    let chores = find(view.root(), "chores").unwrap();
    assert_eq!(
        chores.kind,
        ViewKind::List {
            label: "Chores".into(),
            reorder: false,
            selected: Some("mulch".into()),
            opens_on_click: false,
        }
    );
    let item = |label: &str, checked: Option<bool>, warning: Option<&str>| ViewKind::Item {
        label: label.into(),
        detail: None,
        checked,
        warning: warning.map(Into::into),
        color: None,
        avatar: None,
        status: None,
    };
    let green = ViewKind::Item {
        label: "Mulch".into(),
        detail: None,
        checked: Some(true),
        warning: None,
        color: Some(Color::Green),
        avatar: None,
        status: None,
    };
    assert_eq!(
        kinds(&chores.children),
        [
            ("weed", &item("Weed the beds", Some(false), Some("Overdue"))),
            ("mulch", &green),
            // A warning of only spaces shows nothing.
            ("plain", &item("Look around", None, None)),
        ]
    );
    assert_eq!(
        find(view.root(), "new-chore").unwrap().kind,
        ViewKind::NameField {
            label: "New chore name".into(),
            value: String::new(),
        }
    );
}

#[test]
fn a_selection_outside_the_list_a_card_checkbox_and_an_unlabeled_name_field_are_refused() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    for (case, reason) in [
        (
            "unknown-selection",
            "The list chores selects missing, which isn't one of its items.",
        ),
        (
            "card-with-checkbox",
            "The card plan holds a checkbox, a warning, a color, an avatar or a status, which only list items show.",
        ),
        (
            "unlabeled-name-field",
            "The name field new-chore has no label.",
        ),
        (
            "name-field-with-children",
            "The name field new-chore holds no other nodes.",
        ),
    ] {
        let nodes = instance.render(&format!("nodes:{case}")).unwrap();
        let error = View::from_nodes(nodes).expect_err(case);
        assert_eq!(error.to_string(), reason, "{case}");
    }
}

#[test]
fn checks_names_and_cancels_reach_the_plugin_by_node_id() {
    let Some(probe) = plugins::built("probe_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&probe, &VIEWS, None);

    for event in [
        Event::Checked(Check {
            node: "chores".into(),
            item: "weed".into(),
            checked: true,
        }),
        Event::Named(Naming {
            node: "new-chore".into(),
            name: "Prune the roses".into(),
        }),
        Event::Cancelled("new-chore".into()),
    ] {
        instance.handle_event("checklist", &event).unwrap();
    }

    let nodes = instance.render("events").unwrap();
    assert_eq!(
        plugins::texts(&nodes),
        [
            "checklist Event::Checked(Check { node: \"chores\", item: \"weed\", checked: true })",
            "checklist Event::Named(Naming { node: \"new-chore\", name: \"Prune the roses\" })",
            "checklist Event::Cancelled(\"new-chore\")",
        ]
    );
}

#[test]
fn a_move_reaches_the_plugin_by_node_id_and_the_board_shows_where_the_plugin_put_the_card() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&kit, &VIEWS, None);
    let moved = |node: &str, item: &str, to: &str, position: u32| {
        Event::Moved(Move {
            node: node.into(),
            item: item.into(),
            to: to.into(),
            position,
        })
    };
    assert_eq!(
        board_columns(&instance),
        [
            "todo: write-report fix-bug",
            "doing: review-notes",
            "done: plan-sprint"
        ]
    );

    instance
        .handle_event("board", &moved("work", "write-report", "doing", 1))
        .unwrap();
    assert_eq!(
        last_event(&instance, "board"),
        "Last event: moved write-report in work to doing at 1"
    );
    assert_eq!(
        board_columns(&instance),
        [
            "todo: fix-bug",
            "doing: review-notes write-report",
            "done: plan-sprint"
        ]
    );

    // The plugin refuses moves into Done, so the card stays where it was.
    instance
        .handle_event("board", &moved("work", "fix-bug", "done", 0))
        .unwrap();
    assert_eq!(
        last_event(&instance, "board"),
        "Last event: moved fix-bug in work to done at 0"
    );
    assert_eq!(
        board_columns(&instance),
        [
            "todo: fix-bug",
            "doing: review-notes write-report",
            "done: plan-sprint"
        ]
    );

    instance
        .handle_event("board", &moved("queue", "first", "queue", 2))
        .unwrap();
    let view = View::from_nodes(instance.render("board").unwrap()).unwrap();
    let queue: Vec<&str> = find(view.root(), "queue")
        .unwrap()
        .children
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(queue, ["second", "third", "first"]);
}

/// The text of the page's `last` node, which names the last event.
fn last_event(instance: &RunningPlugin, page: &str) -> String {
    let view = View::from_nodes(instance.render(page).unwrap()).unwrap();
    match &find(view.root(), "last").unwrap().kind {
        ViewKind::Text(text) => text.clone(),
        other => panic!("{other:?}"),
    }
}

fn input_value(instance: &RunningPlugin, id: &str) -> Value {
    let view = View::from_nodes(instance.render("form").unwrap()).unwrap();
    match &find(view.root(), id).unwrap().kind {
        ViewKind::Input { value, .. } => value.clone(),
        other => panic!("{other:?}"),
    }
}

fn field(node: &str, value: Value) -> Field {
    Field {
        node: node.into(),
        value,
    }
}

#[test]
fn selections_header_presses_and_menu_choices_reach_the_plugin_by_node_id() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&kit, &VIEWS, None);
    let target = |item: &str| Target {
        node: "beds".into(),
        item: item.into(),
    };

    for (event, said) in [
        (
            Event::Selected(target("south")),
            "Last event: selected south in beds",
        ),
        (
            Event::Activated(target("north")),
            "Last event: activated north in beds",
        ),
        (
            Event::Chosen("south-water".into()),
            "Last event: chose south-water",
        ),
        (
            Event::Sorted(ColumnPress {
                node: "plants".into(),
                column: "bed".into(),
            }),
            "Last event: sorted plants by bed",
        ),
    ] {
        instance.handle_event("lists", &event).unwrap();
        assert_eq!(last_event(&instance, "lists"), said);
    }
}

#[test]
fn changes_and_submits_reach_the_plugin_by_node_id_with_typed_values() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&kit, &VIEWS, None);

    instance
        .handle_event(
            "form",
            &Event::Changed(field("sown", Value::Date(Some("2026-10-21".into())))),
        )
        .unwrap();

    assert_eq!(
        last_event(&instance, "form"),
        "Last event: changed sown date 2026-10-21"
    );
    assert_eq!(
        input_value(&instance, "sown"),
        Value::Date(Some("2026-10-21".into()))
    );

    let submission = Submission {
        node: "new-plant".into(),
        fields: vec![
            field("name", Value::Text("Chard".into())),
            field("notes", Value::Multiline("Water well.\nMulch.".into())),
            field("indoors", Value::Checkbox(true)),
            field("sun", Value::Choice(Some("partial".into()))),
            field("sown", Value::Date(None)),
            field(
                "transplant",
                Value::DateTime(Some("2026-11-02T08:00:00+01:00".into())),
            ),
        ],
    };
    instance
        .handle_event("form", &Event::Submitted(submission))
        .unwrap();

    assert_eq!(
        last_event(&instance, "form"),
        "Last event: submitted new-plant: name text \"Chard\", \
         notes multiline \"Water well.\\nMulch.\", indoors checkbox true, \
         sun choice partial, sown date none, transplant date-time 2026-11-02T08:00:00+01:00"
    );
    assert_eq!(input_value(&instance, "indoors"), Value::Checkbox(true));
    let view = View::from_nodes(instance.render("table").unwrap()).unwrap();
    let chard = find(view.root(), "plant-4").expect("the plant joined the table");
    assert_eq!(
        chard.kind,
        ViewKind::Row {
            cells: vec!["Chard".into(), "Pots".into(), "-".into()]
        }
    );
}

#[test]
fn a_virtual_list_fetches_only_the_rows_asked_for() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let (instance, _folders) = plugins::running(&kit, &VIEWS, None);
    let view = View::from_nodes(instance.render("seeds").unwrap()).unwrap();
    assert_eq!(
        find(view.root(), "seeds").unwrap().kind,
        ViewKind::VirtualList {
            label: "Seeds".into(),
            rows: 10_000
        }
    );

    let first = check_rows(instance.rows("seeds", "seeds", 0, 40).unwrap(), 40).unwrap();
    let last = check_rows(instance.rows("seeds", "seeds", 9_990, 40).unwrap(), 40).unwrap();

    assert_eq!(first.len(), 40);
    assert_eq!(
        first[0],
        VirtualRow {
            id: "seed-1".into(),
            item: Item {
                label: "Seed 1".into(),
                detail: Some("Batch 1".into()),
                checked: None,
                warning: None,
                color: None,
                avatar: None,
                status: None,
            }
        }
    );
    let labels: Vec<_> = last.iter().map(|row| row.item.label.as_str()).collect();
    assert_eq!(labels.len(), 10);
    assert_eq!(labels.last(), Some(&"Seed 10000"));
    assert_eq!(last[0].item.detail.as_deref(), Some("Batch 2"));
}

#[test]
fn rows_that_break_the_rules_are_refused_with_a_reason() {
    let row = |id: &str, label: &str| VirtualRow {
        id: id.into(),
        item: Item {
            label: label.into(),
            detail: None,
            checked: None,
            warning: None,
            color: None,
            avatar: None,
            status: None,
        },
    };

    for (rows, asked, reason) in [
        (
            vec![row("a", "A"), row("b", "B")],
            1,
            "The plugin returned 2 rows when Noura asked for 1.",
        ),
        (vec![row("a", " ")], 1, "The row a has no label."),
        (vec![row("", "A")], 1, "A row has no ID."),
        (
            vec![row("a", "A"), row("a", "B")],
            2,
            "Two rows have the ID a. Each row needs its own ID.",
        ),
    ] {
        assert_eq!(check_rows(rows, asked).unwrap_err().to_string(), reason);
    }
}

#[test]
fn a_node_of_a_kind_the_host_doesnt_know_fails_the_render_and_the_plugin_keeps_running() {
    let component = wat::parse_str(UNKNOWN_KIND).unwrap();
    let (instance, _folders) = plugins::running(&component, &VIEWS, None);

    let error = instance.render("any").expect_err("the render fails");

    assert!(matches!(error, PluginError::Call(_)), "{error:?}");
    assert_eq!(instance.pages().expect("the plugin still answers"), []);
}

#[test]
fn a_component_that_exports_only_its_view_registers_nothing_else() {
    let component = wat::parse_str(UNKNOWN_KIND).unwrap();
    let (plugin, _folders) = plugins::running(
        &component,
        &[
            "name = \"views\"",
            "name = \"commands\"",
            "name = \"tools\"",
        ],
        None,
    );

    assert_eq!(plugin.pages(), Ok(Vec::new()));
    assert_eq!(
        plugin.commands(),
        Err(PluginError::NotExported {
            interface: "noura:plugin/commands"
        })
    );
    assert_eq!(
        plugin.tools(),
        Err(PluginError::NotExported {
            interface: "noura:plugin/tools"
        })
    );
    assert_eq!(plugin.health().recent_failures, 0);
}

#[test]
fn a_component_that_exports_the_view_interface_without_its_functions_or_types_fails_to_start() {
    for (case, component) in [
        ("missing functions", MISSING_FUNCTIONS),
        ("wrong types", WRONG_TYPES),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let library = tempfile::tempdir().unwrap();
        plugins::write_folder(
            folder.path(),
            &plugins::manifest("probe", "plugin.wasm", &VIEWS),
            "plugin.wasm",
            &wat::parse_str(component).unwrap(),
        );
        let host = plugins::host(library.path());
        host.install(&host.inspect(folder.path()).unwrap()).unwrap();
        let loaded = host.load("probe").unwrap();
        let plugin = host.start(
            &loaded,
            &loaded.manifest().capabilities,
            Services::default(),
        );

        let Err(error) = plugin.pages() else {
            panic!("{case}: the plugin started");
        };
        assert!(
            matches!(error, PluginError::Instantiate(_)),
            "{case}: {error:?}"
        );
    }
}

/// A component exporting `noura:plugin/view@0.1.2` with `pages` alone.
const MISSING_FUNCTIONS: &str = r#"
(component
  (core module $m (func (export "pages")))
  (core instance $i (instantiate $m))
  (func $pages (canon lift (core func $i "pages")))
  (instance $view (export "pages" (func $pages)))
  (export "noura:plugin/view@0.1.2" (instance $view)))
"#;

/// A component exporting `noura:plugin/view@0.1.2` whose functions take
/// and return nothing.
const WRONG_TYPES: &str = r#"
(component
  (core module $m (func (export "f")))
  (core instance $i (instantiate $m))
  (func $f (canon lift (core func $i "f")))
  (instance $view
    (export "pages" (func $f))
    (export "render" (func $f))
    (export "handle-event" (func $f)))
  (export "noura:plugin/view@0.1.2" (instance $view)))
"#;

/// A component exporting `noura:plugin/view@0.1.2` whose `render` returns
/// one node with kind number 48, which `node-kind` doesn't have.
const UNKNOWN_KIND: &str = r#"
(component
  (component $view
    (core module $m
      (memory (export "memory") 1)
      (data (i32.const 8) "\10\00\00\00\01\00\00\00")
      (data (i32.const 16) "\64\00\00\00\04\00\00\00\30")
      (data (i32.const 100) "root")
      (func (export "pages") (result i32) i32.const 200)
      (func (export "render") (param i32 i32) (result i32) i32.const 8)
      (func (export "sidebar") (param i32 i32) (result i32) i32.const 200)
      (func (export "rows") (param i32 i32 i32 i32 i32 i32) (result i32) i32.const 200)
      (func (export "handle-event") (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32))
      (func (export "realloc") (param i32 i32 i32 i32) (result i32) i32.const 1024))
    (core instance $i (instantiate $m))
    (type $color' (enum "red" "orange" "yellow" "green" "blue" "purple" "brown" "gray"))
    (export $color "color" (type $color'))
    (type $avatar' (record (field "text" (option string)) (field "color" (option $color))))
    (export $avatar "avatar" (type $avatar'))
    (type $status' (record (field "label" string) (field "color" $color)))
    (export $status "status" (type $status'))
    (type $item' (record
      (field "label" string) (field "detail" (option string)) (field "checked" (option bool))
      (field "warning" (option string)) (field "color" (option $color))
      (field "avatar" (option $avatar)) (field "status" (option $status))))
    (export $item "item" (type $item'))
    (type $item-list' (record
      (field "label" string) (field "reorder" bool) (field "selected" (option string))
      (field "opens-on-click" bool)))
    (export $item-list "item-list" (type $item-list'))
    (type $name-field' (record (field "label" string) (field "value" string)))
    (export $name-field "name-field" (type $name-field'))
    (type $virtual-list' (record (field "label" string) (field "rows" u32)))
    (export $virtual-list "virtual-list" (type $virtual-list'))
    (type $virtual-row' (record (field "id" string) (field "item" $item)))
    (export $virtual-row "virtual-row" (type $virtual-row'))
    (type $sort-order' (enum "ascending" "descending"))
    (export $sort-order "sort-order" (type $sort-order'))
    (type $column' (record
      (field "id" string) (field "title" string) (field "sorted" (option $sort-order))))
    (export $column "column" (type $column'))
    (type $table' (record (field "label" string) (field "columns" (list $column))))
    (export $table "table" (type $table'))
    (type $form' (record
      (field "label" string) (field "submit" string) (field "required" (list string))))
    (export $form "form" (type $form'))
    (type $value' (variant
      (case "text" string) (case "multiline" string) (case "checkbox" bool)
      (case "choice" (option string)) (case "date" (option string))
      (case "date-time" (option string))))
    (export $value "value" (type $value'))
    (type $choice' (record (field "id" string) (field "label" string)))
    (export $choice "choice" (type $choice'))
    (type $input' (record
      (field "label" string) (field "value" $value) (field "choices" (list $choice))))
    (export $input "input" (type $input'))
    (type $menu-item' (record (field "label" string) (field "enabled" bool)))
    (export $menu-item "menu-item" (type $menu-item'))
    (type $calendar-mode' (enum "month" "week" "day"))
    (export $calendar-mode "calendar-mode" (type $calendar-mode'))
    (type $calendar' (record
      (field "label" string) (field "mode" $calendar-mode) (field "date" string)))
    (export $calendar "calendar" (type $calendar'))
    (type $calendar-entry' (record
      (field "title" string) (field "start" string) (field "end" (option string))
      (field "color" (option $color))))
    (export $calendar-entry "calendar-entry" (type $calendar-entry'))
    (type $icon' (enum "calendar" "done" "folder" "note" "tasks" "person"))
    (export $icon "icon" (type $icon'))
    (type $heading-level' (enum "page" "section" "period"))
    (export $heading-level "heading-level" (type $heading-level'))
    (type $heading' (record
      (field "text" string) (field "level" $heading-level)
      (field "detail" (option string)) (field "icon" (option $icon))))
    (export $heading "heading" (type $heading'))
    (type $empty-state' (record
      (field "title" string) (field "detail" (option string)) (field "icon" (option $icon))))
    (export $empty-state "empty-state" (type $empty-state'))
    (type $editable-style' (enum "title" "body" "add" "line"))
    (export $editable-style "editable-style" (type $editable-style'))
    (type $editable' (record
      (field "label" string) (field "value" string) (field "style" $editable-style)
      (field "focus" bool) (field "icon" (option $icon))))
    (export $editable "editable" (type $editable'))
    (type $date-picker' (record (field "label" string) (field "value" (option string))))
    (export $date-picker "date-picker" (type $date-picker'))
    (type $picker-option' (record
      (field "id" string) (field "label" string) (field "color" (option $color))))
    (export $picker-option "picker-option" (type $picker-option'))
    (type $picker' (record
      (field "label" string) (field "options" (list $picker-option))
      (field "chosen" (option string))))
    (export $picker "picker" (type $picker'))
    (type $grouped-picker-option' (record
      (field "id" string) (field "label" string) (field "detail" (option string))))
    (export $grouped-picker-option "grouped-picker-option" (type $grouped-picker-option'))
    (type $picker-section' (record
      (field "heading" string) (field "options" (list $grouped-picker-option))))
    (export $picker-section "picker-section" (type $picker-section'))
    (type $grouped-picker' (record
      (field "label" string) (field "search" string) (field "sections" (list $picker-section))
      (field "chosen" (option string))))
    (export $grouped-picker "grouped-picker" (type $grouped-picker'))
    (type $message-author' (enum "you" "other"))
    (export $message-author "message-author" (type $message-author'))
    (type $message' (record
      (field "author" $message-author) (field "label" string) (field "text" string)
      (field "detail" (option string)) (field "warning" (option string))))
    (export $message "message" (type $message'))
    (type $activity-state' (enum "waiting" "running" "done" "failed" "denied" "stopped"))
    (export $activity-state "activity-state" (type $activity-state'))
    (type $activity' (record (field "title" string) (field "state" $activity-state)))
    (export $activity "activity" (type $activity'))
    (type $composer' (record
      (field "label" string) (field "value" string) (field "send" string)
      (field "stop" (option string))))
    (export $composer "composer" (type $composer'))
    (type $side-panel' (record (field "label" string) (field "width" u32)))
    (export $side-panel "side-panel" (type $side-panel'))
    (type $pill' (record
      (field "label" string) (field "avatar" (option $avatar)) (field "open" bool)))
    (export $pill "pill" (type $pill'))
    (type $popover' (record (field "label" string) (field "anchor" string)))
    (export $popover "popover" (type $popover'))
    (type $section' (record
      (field "title" string) (field "count" (option u32)) (field "open" (option bool))))
    (export $section "section" (type $section'))
    (type $link-row' (record
      (field "title" string) (field "subtitle" (option string))
      (field "state" (option $activity-state)) (field "chip" (option string))
      (field "detail" (option string))))
    (export $link-row "link-row" (type $link-row'))
    (type $host-kind' (variant (case "waiting") (case "orb-capabilities" string) (case "browser-pane" string) (case "run-location" string) (case "composer-location")))
    (export $host-kind "host-kind" (type $host-kind'))
    (type $node-kind' (variant
      (case "panel" (option string)) (case "text" string)
      (case "markdown" string) (case "button" string)
      (case "list" $item-list) (case "item" $item) (case "virtual-list" $virtual-list)
      (case "table" $table) (case "row" (list string)) (case "form" $form)
      (case "input" $input) (case "name-field" $name-field) (case "menu" string) (case "menu-item" $menu-item)
      (case "separator") (case "board" string) (case "board-column" string)
      (case "card" $item) (case "calendar" $calendar) (case "entry" $calendar-entry)
      (case "heading" $heading) (case "empty" $empty-state) (case "split" u32)
      (case "side-panel" $side-panel) (case "avatar" $avatar) (case "pill" $pill)
      (case "editable" $editable) (case "date-picker" $date-picker) (case "picker" $picker)
      (case "grouped-picker" $grouped-picker)
      (case "conversation" string) (case "message" $message) (case "activity" $activity)
      (case "composer" $composer) (case "popover" $popover) (case "column" u32)
      (case "section" $section) (case "link-row" $link-row) (case "host" $host-kind)))
    (export $node-kind "node-kind" (type $node-kind'))
    (type $node' (record
      (field "id" string) (field "kind" $node-kind) (field "children" (list u32))))
    (export $node "node" (type $node'))
    (type $page' (record (field "id" string) (field "title" string)))
    (export $page "page" (type $page'))
    (type $target' (record (field "node" string) (field "item" string)))
    (export $target "target" (type $target'))
    (type $move' (record
      (field "node" string) (field "item" string) (field "to" string) (field "position" u32)))
    (export $move "move" (type $move'))
    (type $column-press' (record (field "node" string) (field "column" string)))
    (export $column-press "column-press" (type $column-press'))
    (type $field' (record (field "node" string) (field "value" $value)))
    (export $field "field" (type $field'))
    (type $submission' (record (field "node" string) (field "fields" (list $field))))
    (export $submission "submission" (type $submission'))
    (type $check' (record (field "node" string) (field "item" string) (field "checked" bool)))
    (export $check "check" (type $check'))
    (type $naming' (record (field "node" string) (field "name" string)))
    (export $naming "naming" (type $naming'))
    (type $event' (variant
      (case "pressed" string) (case "selected" $target) (case "activated" $target)
      (case "sorted" $column-press) (case "changed" $field)
      (case "submitted" $submission) (case "chosen" string) (case "moved" $move)
      (case "checked" $check) (case "named" $naming) (case "cancelled" string)))
    (export $event "event" (type $event'))
    (func $pages (result (list $page))
      (canon lift (core func $i "pages") (memory (core memory $i "memory"))
        (realloc (core func $i "realloc"))))
    (export "pages" (func $pages))
    (func $render (param "page" string) (result (list $node))
      (canon lift (core func $i "render") (memory (core memory $i "memory"))
        (realloc (core func $i "realloc"))))
    (export "render" (func $render))
    (func $sidebar (param "page" string) (result (list $node))
      (canon lift (core func $i "sidebar") (memory (core memory $i "memory"))
        (realloc (core func $i "realloc"))))
    (export "sidebar" (func $sidebar))
    (func $rows (param "page" string) (param "node" string) (param "start" u32)
      (param "count" u32) (result (list $virtual-row))
      (canon lift (core func $i "rows") (memory (core memory $i "memory"))
        (realloc (core func $i "realloc"))))
    (export "rows" (func $rows))
    (func $handle-event (param "page" string) (param "event" $event)
      (canon lift (core func $i "handle-event") (memory (core memory $i "memory"))
        (realloc (core func $i "realloc"))))
    (export "handle-event" (func $handle-event)))
  (instance $view-instance (instantiate $view))
  (export "noura:plugin/view@0.1.2" (instance $view-instance)))
"#;

fn node(id: &str, kind: NodeKind, children: Vec<u32>) -> Node {
    Node {
        id: id.into(),
        kind,
        children,
    }
}

fn heading(text: &str) -> NodeKind {
    NodeKind::Heading(Heading {
        text: text.into(),
        level: HeadingLevel::Page,
        detail: Some("Today".into()),
        icon: Some(Icon::Tasks),
    })
}

fn empty(title: &str) -> NodeKind {
    NodeKind::Empty(EmptyState {
        title: title.into(),
        detail: Some("  ".into()),
        icon: Some(Icon::Done),
    })
}

fn side_panel(width: u32) -> NodeKind {
    NodeKind::SidePanel(SidePanel {
        label: "Meetings".into(),
        width,
    })
}

fn orb_avatar(text: Option<&str>) -> Avatar {
    Avatar {
        text: text.map(Into::into),
        color: Some(Color::Blue),
    }
}

fn pill(label: &str) -> NodeKind {
    NodeKind::Pill(Pill {
        label: label.into(),
        avatar: Some(orb_avatar(Some("M"))),
        open: true,
    })
}

#[test]
fn a_pill_heads_the_page_and_a_side_panel_ends_it() {
    let view = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1, 2, 3]),
        node("pill", pill("Meetings"), vec![]),
        node("talk", NodeKind::Conversation("Meetings".into()), vec![]),
        node("side", side_panel(320), vec![4]),
        node("look", NodeKind::Avatar(orb_avatar(Some("🗓"))), vec![]),
    ])
    .expect("the view is valid");

    let root = view.root();
    assert_eq!(
        root.children[0].kind,
        ViewKind::Pill {
            label: "Meetings".into(),
            avatar: Some(orb_avatar(Some("M"))),
            open: true,
        }
    );
    assert_eq!(
        root.children[2].kind,
        ViewKind::SidePanel {
            label: "Meetings".into(),
            width: 320,
        }
    );
    assert_eq!(
        root.children[2].children[0].kind,
        ViewKind::Avatar(orb_avatar(Some("🗓")))
    );
}

#[test]
fn a_side_panel_goes_last_in_the_page_and_an_avatar_holds_a_few_letters() {
    let refused = |nodes: Vec<Node>| View::from_nodes(nodes).unwrap_err().to_string();
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1, 2]),
            node("side", side_panel(320), vec![]),
            node("talk", NodeKind::Conversation("Meetings".into()), vec![]),
        ]),
        "The side panel side isn't the last node of the view's own panel."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("box", NodeKind::Panel(None), vec![2]),
            node("side", side_panel(320), vec![]),
        ]),
        "The side panel side isn't the last node of the view's own panel."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("side", side_panel(600), vec![]),
        ]),
        "The side panel side is 600 points wide; it must be 240 to 480."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("pill", pill("  "), vec![]),
        ]),
        "The pill pill has no label."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node(
                "look",
                NodeKind::Avatar(orb_avatar(Some("A name far too long for a circle"))),
                vec![]
            ),
        ]),
        "The avatar of look holds more than an emoji or a few letters."
    );
    let mut item = Item {
        label: "Meetings".into(),
        detail: None,
        checked: None,
        warning: None,
        color: None,
        avatar: Some(orb_avatar(None)),
        status: Some(ItemStatus {
            label: " ".into(),
            color: Color::Blue,
        }),
    };
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node(
                "orbs",
                NodeKind::List(plugin_host::ItemList {
                    label: "Orbs".into(),
                    reorder: false,
                    selected: None,
                    opens_on_click: true,
                }),
                vec![2]
            ),
            node("meetings", NodeKind::Item(item.clone()), vec![]),
        ]),
        "The item meetings has a status without a label."
    );
    item.status = None;
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("plans", NodeKind::Board("Plans".into()), vec![2]),
            node("now", NodeKind::BoardColumn("Now".into()), vec![3]),
            node("meetings", NodeKind::Card(item), vec![]),
        ]),
        "The card meetings holds a checkbox, a warning, a color, an avatar or a status, \
         which only list items show."
    );
}

#[test]
fn headings_and_empty_states_hold_their_buttons() {
    let view = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1, 3]),
        node("title", heading("Tasks"), vec![2]),
        node("new", NodeKind::Button("New task".into()), vec![]),
        node("none", empty("No tasks here"), vec![]),
    ])
    .expect("the view is valid");

    let root = view.root();
    assert_eq!(
        root.children[0].kind,
        ViewKind::Heading {
            text: "Tasks".into(),
            level: HeadingLevel::Page,
            detail: Some("Today".into()),
            icon: Some(Icon::Tasks),
        }
    );
    assert_eq!(root.children[0].children[0].id, "new");
    // A detail of only spaces says nothing.
    assert_eq!(
        root.children[1].kind,
        ViewKind::Empty {
            title: "No tasks here".into(),
            detail: None,
            icon: Some(Icon::Done),
        }
    );
}

#[test]
fn a_heading_with_more_than_buttons_and_choices_or_without_text_is_refused() {
    let holds_text = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1]),
        node("title", heading("Tasks"), vec![2]),
        node("line", NodeKind::Text("Hi".into()), vec![]),
    ])
    .expect_err("text in a heading");
    assert_eq!(
        holds_text.to_string(),
        "The heading title holds line, which isn't a button, a choice or a picker."
    );

    let blank = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1]),
        node("none", empty(" "), vec![]),
    ])
    .expect_err("a blank empty state");
    assert!(blank.to_string().contains("label"), "{blank}");
}

#[test]
fn a_split_holds_two_panels_and_a_first_pane_of_a_drawable_width() {
    let split = |width: u32, children: Vec<Node>| {
        let mut nodes = vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("panes", NodeKind::Split(width), Vec::new()),
        ];
        for (index, child) in children.into_iter().enumerate() {
            nodes[1].children.push(u32::try_from(index + 2).unwrap());
            nodes.push(child);
        }
        View::from_nodes(nodes)
    };
    let panel = |id: &str| node(id, NodeKind::Panel(None), Vec::new());

    let view = split(384, vec![panel("list"), panel("detail")]).expect("a split of two panels");
    let panes = &view.root().children[0];
    assert_eq!(panes.kind, ViewKind::Split { first_width: 384 });
    assert_eq!(panes.children.len(), 2);

    let one = split(384, vec![panel("list")]).expect_err("one pane");
    assert_eq!(
        one.to_string(),
        "The split panes holds 1 nodes and 1 panels; it holds two panels."
    );
    let text = split(
        384,
        vec![
            panel("list"),
            node("line", NodeKind::Text("Hi".into()), vec![]),
        ],
    )
    .expect_err("text for a pane");
    assert!(text.to_string().contains("two panels"), "{text}");
    let narrow = split(100, vec![panel("list"), panel("detail")]).expect_err("too narrow");
    assert!(narrow.to_string().contains("160 to 640"), "{narrow}");
}

/// A view of one panel holding `leaf`, the node under test.
fn holding(leaf: NodeKind) -> Result<View, plugin_host::ViewError> {
    View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1]),
        node("leaf", leaf, vec![]),
    ])
}

fn option(id: &str, label: &str, color: Option<Color>) -> PickerOption {
    PickerOption {
        id: id.into(),
        label: label.into(),
        color,
    }
}

fn picker(options: Vec<PickerOption>, chosen: Option<&str>) -> NodeKind {
    NodeKind::Picker(plugin_host::Picker {
        label: "Priority".into(),
        options,
        chosen: chosen.map(str::to_owned),
    })
}

#[test]
fn editable_text_date_pickers_and_pickers_become_their_view_kinds() {
    let view = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1, 2, 3]),
        node(
            "title",
            NodeKind::Editable(Editable {
                label: "Title".into(),
                value: "Buy seeds".into(),
                style: EditableStyle::Title,
                focus: true,
                icon: None,
            }),
            vec![],
        ),
        node(
            "due",
            NodeKind::DatePicker(DatePicker {
                label: "Due date".into(),
                value: Some("2026-11-21".into()),
            }),
            vec![],
        ),
        node(
            "priority",
            picker(
                vec![
                    option("low", "Low", Some(Color::Blue)),
                    option("high", "High", None),
                ],
                Some("high"),
            ),
            vec![],
        ),
    ])
    .expect("the view is valid");

    let kinds: Vec<&ViewKind> = view
        .root()
        .children
        .iter()
        .map(|child| &child.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            &ViewKind::Editable {
                label: "Title".into(),
                value: "Buy seeds".into(),
                style: EditableStyle::Title,
                focus: true,
                icon: None,
            },
            &ViewKind::DatePicker {
                label: "Due date".into(),
                value: Some("2026-11-21".into()),
            },
            &ViewKind::Picker {
                label: "Priority".into(),
                options: vec![
                    option("low", "Low", Some(Color::Blue)),
                    option("high", "High", None),
                ],
                chosen: Some("high".into()),
                mark: PickerMark::Flag,
            },
        ]
    );
}

/// A picker has the mark its plugin gives it, and a flag without one. A
/// mark for a node the view doesn't have, or for another kind of node, does
/// nothing, as an icon does.
#[test]
fn a_mark_reaches_its_picker_and_no_other_node() {
    let view = View::from_drawn(Drawn {
        nodes: vec![
            node("root", NodeKind::Panel(None), vec![1, 2, 3]),
            node(
                "status",
                picker(vec![option("on", "On", Some(Color::Green))], None),
                vec![],
            ),
            node(
                "priority",
                picker(vec![option("high", "High", Some(Color::Red))], None),
                vec![],
            ),
            node("add", NodeKind::Button("Add".into()), vec![]),
        ],
        icons: [
            ("gone".to_owned(), ButtonIcon::Create),
            ("status".to_owned(), ButtonIcon::Create),
        ]
        .into(),
        marks: [
            ("status".to_owned(), PickerMark::Dot),
            ("gone".to_owned(), PickerMark::Dot),
            ("add".to_owned(), PickerMark::Dot),
        ]
        .into(),
        ..Drawn::default()
    })
    .expect("the view is valid");

    let [status, priority, add] = &view.root().children[..] else {
        panic!("{:?}", view.root());
    };
    let mark = |node: &ViewNode| match node.kind {
        ViewKind::Picker { mark, .. } => mark,
        _ => panic!("not a picker: {node:?}"),
    };
    assert_eq!(mark(status), PickerMark::Dot);
    assert_eq!(mark(priority), PickerMark::Flag);
    assert_eq!((status.icon, add.icon), (None, None));
}

#[test]
fn unlabeled_or_malformed_editable_text_date_pickers_and_pickers_are_refused() {
    let refused = |leaf: NodeKind| holding(leaf).expect_err("refused").to_string();
    assert_eq!(
        refused(NodeKind::Editable(Editable {
            label: " ".into(),
            value: String::new(),
            style: EditableStyle::Add,
            focus: false,
            icon: None,
        })),
        "The editable text leaf has no label."
    );
    assert_eq!(
        refused(NodeKind::DatePicker(DatePicker {
            label: "Due date".into(),
            value: Some("21/11/2026".into()),
        })),
        "The date picker leaf holds 21/11/2026, which isn't a date in the form YYYY-MM-DD."
    );
    assert_eq!(
        refused(picker(Vec::new(), None)),
        "The picker leaf has no options."
    );
    assert_eq!(
        refused(picker(vec![option("low", "Low", None)], Some("high"))),
        "The picker leaf chooses high, which isn't one of its options."
    );
    assert_eq!(
        refused(picker(
            vec![option("low", "Low", None), option("low", "Lower", None)],
            None
        )),
        "The picker leaf has two options with the ID low."
    );
    assert_eq!(
        refused(picker(vec![option("low", " ", None)], None)),
        "The option low of the picker leaf has no label."
    );
    // They hold no other nodes.
    let parent = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1]),
        node(
            "leaf",
            picker(vec![option("low", "Low", None)], None),
            vec![2],
        ),
        node("line", NodeKind::Text("Hi".into()), vec![]),
    ])
    .expect_err("a picker with children");
    assert_eq!(parent.to_string(), "The picker leaf holds no other nodes.");
}

fn grouped_option(id: &str, label: &str, detail: Option<&str>) -> GroupedPickerOption {
    GroupedPickerOption {
        id: id.into(),
        label: label.into(),
        detail: detail.map(str::to_owned),
    }
}

fn section(heading: &str, options: Vec<GroupedPickerOption>) -> PickerSection {
    PickerSection {
        heading: heading.into(),
        options,
    }
}

fn grouped(sections: Vec<PickerSection>, chosen: Option<&str>) -> NodeKind {
    NodeKind::GroupedPicker(GroupedPicker {
        label: "Model".into(),
        search: "Search models".into(),
        sections,
        chosen: chosen.map(str::to_owned),
    })
}

#[test]
fn a_grouped_picker_becomes_its_view_kind_with_an_option_in_two_sections() {
    let sections = vec![
        section("Recent", vec![grouped_option("a/one", "One", Some("A"))]),
        section(
            "A",
            vec![
                grouped_option("a/one", "One", Some(" ")),
                grouped_option("a/two", "Two", None),
            ],
        ),
    ];
    let view = holding(grouped(sections, Some("a/one"))).expect("the view is valid");
    assert_eq!(
        view.root().children[0].kind,
        ViewKind::GroupedPicker {
            label: "Model".into(),
            search: "Search models".into(),
            // A blank detail reads as none.
            sections: vec![
                section("Recent", vec![grouped_option("a/one", "One", Some("A"))]),
                section(
                    "A",
                    vec![
                        grouped_option("a/one", "One", None),
                        grouped_option("a/two", "Two", None),
                    ],
                ),
            ],
            chosen: Some("a/one".into()),
        }
    );
}

#[test]
fn malformed_grouped_pickers_are_refused() {
    let refused = |leaf: NodeKind| holding(leaf).expect_err("refused").to_string();
    let one = || vec![grouped_option("one", "One", None)];
    assert_eq!(
        refused(grouped(Vec::new(), None)),
        "The grouped picker leaf has no sections."
    );
    assert_eq!(
        refused(grouped(vec![section("A", Vec::new())], None)),
        "The section A of the grouped picker leaf has no options."
    );
    assert_eq!(
        refused(grouped(vec![section(" ", one())], None)),
        "The grouped picker leaf has a section without a heading."
    );
    assert_eq!(
        refused(grouped(vec![section("A", [one(), one()].concat())], None)),
        "The section A of the grouped picker leaf has two options with the ID one."
    );
    assert_eq!(
        refused(grouped(
            vec![section("A", vec![grouped_option("one", "", None)])],
            None
        )),
        "The option one of the grouped picker leaf has no label."
    );
    assert_eq!(
        refused(grouped(
            vec![section("A", vec![grouped_option(" ", "One", None)])],
            None
        )),
        "The grouped picker leaf has an option without an ID."
    );
    assert_eq!(
        refused(grouped(vec![section("A", one())], Some("two"))),
        "The grouped picker leaf chooses two, which isn't one of its options."
    );
    let many = (0..=plugin_host::MAX_PICKER_OPTIONS)
        .map(|index| grouped_option(&index.to_string(), "Option", None))
        .collect();
    assert_eq!(
        refused(grouped(vec![section("A", many)], None)),
        "The grouped picker leaf holds 10001 options; a grouped picker holds at most 10000."
    );
    let NodeKind::GroupedPicker(mut unlabeled) = grouped(vec![section("A", one())], None) else {
        unreachable!();
    };
    unlabeled.label = " ".into();
    assert_eq!(
        refused(NodeKind::GroupedPicker(unlabeled.clone())),
        "The grouped picker leaf has no label."
    );
    unlabeled.label = "Model".into();
    unlabeled.search = String::new();
    assert_eq!(
        refused(NodeKind::GroupedPicker(unlabeled)),
        "The grouped picker leaf has no search placeholder."
    );
}

fn message(author: MessageAuthor, label: &str, text: &str) -> NodeKind {
    NodeKind::Message(Message {
        author,
        label: label.into(),
        text: text.into(),
        detail: Some(" ".into()),
        warning: None,
    })
}

fn composer(label: &str, stop: Option<&str>) -> NodeKind {
    NodeKind::Composer(Composer {
        label: label.into(),
        value: String::new(),
        send: "Send".into(),
        stop: stop.map(str::to_owned),
    })
}

fn choice(id: &str) -> Node {
    node(
        id,
        NodeKind::Input(Input {
            label: "Model".into(),
            value: Value::Choice(Some("small".into())),
            choices: vec![Choice {
                id: "small".into(),
                label: "Small".into(),
            }],
        }),
        vec![],
    )
}

#[test]
fn a_conversation_holds_messages_steps_and_a_composer_last() {
    let talk = NodeKind::Conversation("Garden helper".into());
    let view = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1]),
        node("talk", talk.clone(), vec![2, 3, 5, 6]),
        node(
            "asked",
            message(MessageAuthor::You, "You", "Beans?"),
            vec![],
        ),
        node(
            "looked",
            NodeKind::Activity(Activity {
                title: "Read the calendar".into(),
                state: ActivityState::Done,
            }),
            vec![4],
        ),
        node("found", NodeKind::Markdown("After frost.".into()), vec![]),
        node(
            "answer",
            message(MessageAuthor::Other, "Helper", "Soon."),
            vec![],
        ),
        node("next", composer("Message", Some("Stop")), vec![7, 8]),
        choice("model"),
        node("attach", NodeKind::Button("Attach".into()), vec![]),
    ])
    .expect("a conversation");
    let talk_node = &view.root().children[0];
    assert_eq!(
        talk_node.kind,
        ViewKind::Conversation {
            label: "Garden helper".into()
        }
    );
    // A blank detail reads as none.
    assert_eq!(
        talk_node.children[0].kind,
        ViewKind::Message {
            author: MessageAuthor::You,
            label: "You".into(),
            text: "Beans?".into(),
            detail: None,
            warning: None,
        }
    );
    assert_eq!(talk_node.children[1].children.len(), 1);
    assert_eq!(
        talk_node.children[3].kind,
        ViewKind::Composer {
            label: "Message".into(),
            value: String::new(),
            send: "Send".into(),
            stop: Some("Stop".into()),
        }
    );

    let refused = |nodes: Vec<Node>| View::from_nodes(nodes).unwrap_err().to_string();
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("talk", talk.clone(), vec![2, 3]),
            node("next", composer("Message", None), vec![]),
            node("asked", message(MessageAuthor::You, "You", "Hi"), vec![]),
        ]),
        "The conversation talk holds the composer next before its last node."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("next", composer("Message", None), vec![2]),
            node("line", NodeKind::Text("Hi".into()), vec![]),
        ]),
        "The composer next holds line, which isn't a button, a choice or a grouped picker."
    );
    assert_eq!(
        refused(vec![
            node(
                "root",
                NodeKind::Form(Form {
                    label: "Outer".into(),
                    submit: "Save".into(),
                    required: vec![],
                }),
                vec![1],
            ),
            node("next", composer("Message", None), vec![]),
        ]),
        "The composer next sits inside a form."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("asked", message(MessageAuthor::You, "You", "Hi"), vec![2]),
            node("line", NodeKind::Text("Hi".into()), vec![]),
        ]),
        "The message asked is yours and holds line; only another author's message holds nodes."
    );
    for (kind, reason) in [
        (
            NodeKind::Conversation(" ".into()),
            "The conversation talk has no label.",
        ),
        (
            message(MessageAuthor::Other, " ", "Hi"),
            "The message talk has no label.",
        ),
        (composer(" ", None), "The composer talk has no label."),
        (
            composer("Message", Some(" ")),
            "The composer talk has a stop button without a label.",
        ),
    ] {
        assert_eq!(
            refused(vec![
                node("root", NodeKind::Panel(None), vec![1]),
                node("talk", kind, vec![]),
            ]),
            reason
        );
    }
}

#[test]
fn a_composer_holds_a_grouped_picker_with_one_choice_in_it() {
    let models = || {
        grouped(
            vec![section("A", vec![grouped_option("a/one", "One", None)])],
            None,
        )
    };
    let view = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1]),
        node("next", composer("Message", None), vec![2, 4]),
        node("model", models(), vec![3]),
        choice("effort"),
        node("attach", NodeKind::Button("Attach".into()), vec![]),
    ])
    .expect("a picker with its effort in a composer");
    let picker = &view.root().children[0].children[0];
    assert!(matches!(picker.kind, ViewKind::GroupedPicker { .. }));
    assert_eq!(picker.children.len(), 1);
    assert_eq!(picker.children[0].id, "effort");
    // A grouped picker with nothing in it sits in a composer too.
    View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1]),
        node("next", composer("Message", None), vec![2]),
        node("model", models(), vec![]),
    ])
    .expect("a picker in a composer");

    let refused = |nodes: Vec<Node>| View::from_nodes(nodes).unwrap_err().to_string();
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("next", composer("Message", None), vec![2]),
            node("model", models(), vec![3, 4]),
            choice("effort"),
            choice("speed"),
        ]),
        "The grouped picker model holds more than one choice."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("next", composer("Message", None), vec![2]),
            node("model", models(), vec![3]),
            node("attach", NodeKind::Button("Attach".into()), vec![]),
        ]),
        "The grouped picker model holds attach, which isn't a choice."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("next", composer("Message", None), vec![2]),
            node("model", models(), vec![3]),
            node(
                "note",
                NodeKind::Input(Input {
                    label: "Note".into(),
                    value: Value::Text(String::new()),
                    choices: vec![],
                }),
                vec![],
            ),
        ]),
        "The grouped picker model holds note, which isn't a choice."
    );
    // Outside a composer, a grouped picker still holds nothing.
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("model", models(), vec![2]),
            choice("effort"),
        ]),
        "The grouped picker model holds effort outside a composer."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node(
                "side",
                NodeKind::SidePanel(SidePanel {
                    label: "Chat".into(),
                    width: 320,
                }),
                vec![2],
            ),
            node("model", models(), vec![3]),
            choice("effort"),
        ]),
        "The grouped picker model holds effort outside a composer."
    );
    // A choice in a grouped picker holds nothing either.
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("next", composer("Message", None), vec![2]),
            node("model", models(), vec![3]),
            node(
                "effort",
                NodeKind::Input(Input {
                    label: "Effort".into(),
                    value: Value::Choice(None),
                    choices: vec![Choice {
                        id: "low".into(),
                        label: "Low".into(),
                    }],
                }),
                vec![4],
            ),
            node("line", NodeKind::Text("Hi".into()), vec![]),
        ]),
        "The input effort holds no other nodes."
    );
}

#[test]
fn a_composer_holds_the_access_menu_and_no_other_part_of_a_page() {
    let holds = |host: HostKind| {
        View::from_nodes(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("next", composer("Message", None), vec![2]),
            node("part", NodeKind::Host(host), vec![]),
        ])
    };
    let orb = "orb_00000000000000000000000000";
    let view = holds(HostKind::OrbCapabilities(orb.into())).expect("the access menu");
    assert_eq!(
        view.root().children[0].children[0].kind,
        ViewKind::Host(HostKind::OrbCapabilities(orb.into()))
    );
    holds(HostKind::ComposerLocation).expect("the location chip");
    // It names its Orb there as anywhere else.
    holds(HostKind::OrbCapabilities(" ".into())).unwrap_err();
    for other in [
        HostKind::Waiting,
        HostKind::BrowserPane("run".into()),
        HostKind::RunLocation("run".into()),
    ] {
        holds(other).unwrap_err();
    }
}

#[test]
fn an_answer_holds_its_sources_then_its_details() {
    let sources = || NodeKind::Markdown("Sources\n\n- [Frost dates](https://example.com)".into());
    let details = || NodeKind::Text("Claude Opus 5.6 · 42 s · 14:05".into());
    // The answer at node 1 holds the nodes after it, in order.
    let answer = |author: MessageAuthor, children: Vec<NodeKind>| {
        let held = (2..2 + children.len()).map(|index| u32::try_from(index).unwrap());
        let mut nodes = vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("answer", message(author, "Helper", "Soon."), held.collect()),
        ];
        for (index, kind) in children.into_iter().enumerate() {
            nodes.push(node(&format!("part{index}"), kind, vec![]));
        }
        View::from_nodes(nodes)
    };

    let view = answer(MessageAuthor::Other, vec![sources(), sources(), details()])
        .expect("an answer with sources and details");
    let parts: Vec<&ViewKind> = view.root().children[0]
        .children
        .iter()
        .map(|part| &part.kind)
        .collect();
    assert_eq!(
        parts,
        [
            &ViewKind::Markdown("Sources\n\n- [Frost dates](https://example.com)".into()),
            &ViewKind::Markdown("Sources\n\n- [Frost dates](https://example.com)".into()),
            &ViewKind::Text("Claude Opus 5.6 · 42 s · 14:05".into()),
        ]
    );
    answer(MessageAuthor::Other, vec![details()]).expect("details alone");
    answer(MessageAuthor::Other, vec![sources()]).expect("sources alone");
    answer(MessageAuthor::Other, vec![NodeKind::Text(String::new())]).expect("no details known");

    let refused = |author, children| answer(author, children).unwrap_err().to_string();
    assert_eq!(
        refused(MessageAuthor::Other, vec![details(), sources()]),
        "The message answer holds its details part0 before its last node."
    );
    assert_eq!(
        refused(MessageAuthor::Other, vec![details(), details()]),
        "The message answer holds its details part0 before its last node."
    );
    for kind in [
        NodeKind::Button("Copy".into()),
        NodeKind::Panel(None),
        message(MessageAuthor::Other, "Helper", "More."),
    ] {
        assert_eq!(
            refused(MessageAuthor::Other, vec![kind, details()]),
            "The message answer holds part0, which isn't Markdown or a text."
        );
    }
    assert_eq!(
        refused(MessageAuthor::You, vec![details()]),
        "The message answer is yours and holds part0; only another author's message holds nodes."
    );
    assert_eq!(
        refused(MessageAuthor::You, vec![sources()]),
        "The message answer is yours and holds part0; only another author's message holds nodes."
    );
}

#[test]
fn a_popover_lays_out_its_children_beside_an_item_a_card_an_entry_or_a_button() {
    let popover = |anchor: &str, label: &str, children: Vec<Node>| {
        let mut nodes = vec![
            node("root", NodeKind::Panel(None), vec![1, 2]),
            node("add", NodeKind::Button("Add".into()), Vec::new()),
            node(
                "details",
                NodeKind::Popover(Popover {
                    label: label.into(),
                    anchor: anchor.into(),
                }),
                Vec::new(),
            ),
        ];
        for (index, child) in children.into_iter().enumerate() {
            nodes[2].children.push(u32::try_from(index + 3).unwrap());
            nodes.push(child);
        }
        View::from_nodes(nodes)
    };
    let line = || node("line", NodeKind::Text("Tomorrow".into()), Vec::new());

    let view = popover("add", "Dentist", vec![line()]).expect("a popover beside a button");
    let details = &view.root().children[1];
    assert_eq!(
        details.kind,
        ViewKind::Popover {
            label: "Dentist".into(),
            anchor: "add".into(),
        }
    );
    assert_eq!(details.children[0].kind, ViewKind::Text("Tomorrow".into()));

    let unlabeled = popover("add", " ", vec![]).expect_err("no label");
    assert_eq!(unlabeled.to_string(), "The popover details has no label.");
    let missing = popover("gone", "Dentist", vec![]).expect_err("no such node");
    assert_eq!(
        missing.to_string(),
        "The popover details points at gone, which isn't an item, a card, an entry or a \
         button of the view."
    );
    let text = popover("line", "Dentist", vec![line()]).expect_err("text isn't an anchor");
    assert!(text.to_string().contains("points at line"), "{text}");
    let nested = popover(
        "add",
        "Dentist",
        vec![node(
            "inner",
            NodeKind::Popover(Popover {
                label: "Inner".into(),
                anchor: "add".into(),
            }),
            Vec::new(),
        )],
    )
    .expect_err("a popover in a popover");
    assert_eq!(
        nested.to_string(),
        "The popover inner sits in another popover."
    );
}

#[test]
fn a_column_holds_sections_of_link_rows() {
    let row = |title: &str| {
        NodeKind::LinkRow(LinkRow {
            title: title.into(),
            subtitle: Some("Reading twilio.com/pricing".into()),
            state: Some(ActivityState::Running),
            chip: Some(" ".into()),
            detail: Some("6 min".into()),
        })
    };
    let section = |title: &str, open: Option<bool>| {
        NodeKind::Section(Section {
            title: title.into(),
            count: Some(1),
            open,
        })
    };
    let view = View::from_nodes(vec![
        node("root", NodeKind::Panel(None), vec![1]),
        node("home", NodeKind::Column(640), vec![2, 4]),
        node("running", section("Running", None), vec![3]),
        node("run", row("Compare providers"), vec![]),
        node("done", section("Done", Some(false)), vec![]),
    ])
    .unwrap();
    let column = &view.root().children[0];
    assert_eq!(column.kind, ViewKind::Column { width: 640 });
    assert_eq!(
        column.children[0].children[0].kind,
        ViewKind::LinkRow {
            title: "Compare providers".into(),
            subtitle: Some("Reading twilio.com/pricing".into()),
            state: Some(ActivityState::Running),
            chip: None,
            detail: Some("6 min".into()),
        }
    );
    assert_eq!(
        column.children[1].kind,
        ViewKind::Section {
            title: "Done".into(),
            count: Some(1),
            open: Some(false),
        }
    );

    let refused = |nodes: Vec<Node>| View::from_nodes(nodes).unwrap_err().to_string();
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("home", NodeKind::Column(1200), vec![]),
        ]),
        "The column home is 1200 points wide; it must be 320 to 960."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("done", section(" ", None), vec![]),
        ]),
        "The section done has no label."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("run", row(" "), vec![2]),
            node("line", NodeKind::Text("More".into()), vec![]),
        ]),
        "The link row run has no label."
    );
    assert_eq!(
        refused(vec![
            node("root", NodeKind::Panel(None), vec![1]),
            node("run", row("Compare providers"), vec![2]),
            node("line", NodeKind::Text("More".into()), vec![]),
        ]),
        "The link row run holds no other nodes."
    );
}
