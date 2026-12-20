//! The UI kit through AccessKit: a test plugin's lists, tables, forms,
//! menus and virtual list, their roles and labels, their keyboard paths,
//! and the events they send back to the plugin by node ID.

use crate::support;
use std::time::{Duration, Instant};

use app_core::{ColumnPress, PluginEvent, PluginPlace};
use egui::{
    Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase,
    accesskit::{Role, SortDirection, Toggled},
    vec2,
};
use egui_kittest::{
    Harness,
    kittest::{By, NodeT, Queryable},
};
use support::{
    Busy, FakePicker, create_workspace,
    kit::{Ui, focused, is_selected, labels, last_event, open_page, opened},
    plugins::{self, install_and_enable},
    press, press_with, settle,
};

impl Busy for Windows {
    fn busy(&self) -> bool {
        self.windows[self.shown].is_busy()
    }
}

fn option<'a, S>(harness: &'a Harness<'static, S>, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::ListBoxOption, label)
}

#[test]
fn list_items_are_selected_by_click_and_arrow_keys_and_opened_with_enter() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Lists");

    let list = harness.get_by_role_and_label(Role::ListBox, "Beds");
    assert_eq!(
        labels(list.get_all_by_role(Role::ListBoxOption)),
        ["North bed", "South bed", "Herb spiral"]
    );
    assert_eq!(
        option(harness, "North bed").accesskit_node().description(),
        Some("Tomatoes".into())
    );
    assert!(harness.unnamed_widgets().is_empty());

    option(harness, "North bed").click();
    settle(harness);
    assert_eq!(last_event(harness), "selected north in beds");
    assert!(option(harness, "North bed").is_focused());
    assert!(is_selected(&option(harness, "North bed")));

    press(harness, Key::ArrowDown);
    assert_eq!(last_event(harness), "selected south in beds");
    assert!(option(harness, "South bed").is_focused());
    assert!(is_selected(&option(harness, "South bed")));
    assert!(!is_selected(&option(harness, "North bed")));

    press(harness, Key::End);
    assert_eq!(last_event(harness), "selected herbs in beds");
    press(harness, Key::Home);
    assert_eq!(last_event(harness), "selected north in beds");
    press(harness, Key::Enter);
    assert_eq!(last_event(harness), "activated north in beds");

    // The list is one stop in the Tab order, on its selected item.
    press(harness, Key::Tab);
    assert_eq!(focused(harness).as_deref(), Some("More"));
    press_with(harness, Modifiers::SHIFT, Key::Tab);
    assert!(option(harness, "North bed").is_focused());

    let pos = option(harness, "Herb spiral").rect().center();
    double_click_at(harness, pos);
    assert_eq!(last_event(harness), "activated herbs in beds");
    assert!(is_selected(&option(harness, "Herb spiral")));
}

/// Double-click at `pos`. Both clicks land in one frame: the harness
/// steps a quarter second per event, slower than a double-click.
fn double_click_at(harness: &mut Ui, pos: egui::Pos2) {
    let button = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.input_mut().events.extend([
        Event::PointerMoved(pos),
        button(true),
        button(false),
        button(true),
        button(false),
    ]);
    harness.step();
    settle(harness);
}

#[test]
fn an_items_menu_opens_from_the_keyboard_and_sends_the_chosen_item() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Lists");
    option(harness, "South bed").click();
    settle(harness);

    press_with(harness, Modifiers::SHIFT, Key::F10);

    let menu = harness.get_by_label("Actions for South bed");
    assert_eq!(
        labels(menu.get_all_by_role(Role::MenuItem)),
        ["Water", "Harvest", "Remove"]
    );
    assert!(
        menu.get_by_role_and_label(Role::MenuItem, "Harvest")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        menu.get_by_role_and_label(Role::MenuItem, "Water")
            .is_focused()
    );
    assert!(harness.unnamed_widgets().is_empty());
    // The arrow skips the disabled item.
    press(harness, Key::ArrowDown);
    assert_eq!(focused(harness).as_deref(), Some("Remove"));
    press(harness, Key::Enter);

    assert_eq!(last_event(harness), "chose south-remove");
    assert!(harness.query_by_label("Actions for South bed").is_none());
    assert!(option(harness, "South bed").is_focused());

    press(harness, Key::Menu);
    assert!(harness.query_by_label("Actions for South bed").is_some());
    press(harness, Key::Escape);
    assert!(harness.query_by_label("Actions for South bed").is_none());
    assert!(option(harness, "South bed").is_focused());

    option(harness, "North bed").click_secondary();
    settle(harness);
    harness
        .get_by_label("Actions for North bed")
        .get_by_role_and_label(Role::MenuItem, "Water")
        .click();
    settle(harness);
    assert_eq!(last_event(harness), "chose north-water");
}

#[test]
fn a_menu_button_opens_its_menu_from_the_keyboard() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Lists");

    harness.get_by_role_and_label(Role::Button, "More").focus();
    settle(harness);
    press(harness, Key::Enter);

    let menu = harness.get_by_label("More actions");
    assert_eq!(
        labels(menu.get_all_by_role(Role::MenuItem)),
        ["Refresh", "Export"]
    );
    assert!(
        menu.get_by_role_and_label(Role::MenuItem, "Export")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        menu.get_by_role_and_label(Role::MenuItem, "Refresh")
            .is_focused()
    );
    press(harness, Key::Enter);

    assert_eq!(last_event(harness), "chose refresh");
    assert!(harness.query_by_label("More actions").is_none());
    assert_eq!(focused(harness).as_deref(), Some("More"));
}

#[test]
fn a_list_rows_more_button_shows_on_keyboard_focus_without_hover() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Lists");

    assert!(harness.query_by_label("More actions").is_none());
    option(harness, "South bed").focus();
    settle(harness);
    assert!(option(harness, "South bed").is_focused());
    let more = harness.get_by_role_and_label(Role::Button, "More actions");
    assert_eq!(
        more.accesskit_node().description().as_deref(),
        Some("Actions for South bed")
    );
    assert_eq!(
        harness
            .query_all_by_role_and_label(Role::Button, "More actions")
            .count(),
        1
    );
}

/// The text of each cell in the table, row by row.
fn cells(harness: &Ui) -> Vec<String> {
    labels(
        harness
            .get_by_role_and_label(Role::Table, "Plants")
            .get_all_by_role(Role::Cell),
    )
}

fn header<'a>(harness: &'a Ui, title: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::ColumnHeader, title)
}

#[test]
fn a_table_exposes_its_header_rows_and_cells_and_a_header_press_sorts() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Table");

    let table = harness.get_by_role_and_label(Role::Table, "Plants");
    assert_eq!(
        labels(table.get_all_by_role(Role::ColumnHeader)),
        ["Plant", "Bed", "Sown"]
    );
    // The header row, then a row per plant.
    assert_eq!(table.get_all_by_role(Role::Row).count(), 4);
    assert_eq!(
        cells(harness),
        [
            "Basil",
            "Herb spiral",
            "2026-04-02",
            "Bean",
            "South bed",
            "2026-05-01",
            "Tomato",
            "North bed",
            "2026-03-15",
        ]
    );
    assert_eq!(
        header(harness, "Plant").accesskit_node().sort_direction(),
        Some(SortDirection::Ascending)
    );
    assert!(harness.unnamed_widgets().is_empty());

    header(harness, "Sown").click();
    settle(harness);

    assert_eq!(last_event(harness), "sorted plants by sown");
    assert_eq!(cells(harness)[0], "Tomato");
    assert_eq!(
        header(harness, "Sown").accesskit_node().sort_direction(),
        Some(SortDirection::Ascending)
    );
    assert_eq!(
        header(harness, "Plant").accesskit_node().sort_direction(),
        None
    );

    // A header takes the keyboard too.
    header(harness, "Sown").focus();
    settle(harness);
    press(harness, Key::Enter);
    assert_eq!(cells(harness)[0], "Bean");
    assert_eq!(
        header(harness, "Sown").accesskit_node().sort_direction(),
        Some(SortDirection::Descending)
    );
}

fn row<'a>(harness: &'a Ui, first_cell: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::Row, first_cell)
}

#[test]
fn table_rows_select_from_the_keyboard_and_open_their_menu_by_right_click_or_key() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Table");

    row(harness, "Basil").click();
    settle(harness);
    assert_eq!(last_event(harness), "selected basil in plants");
    press(harness, Key::ArrowDown);
    assert_eq!(last_event(harness), "selected bean in plants");
    assert!(row(harness, "Bean").is_focused());
    assert!(is_selected(&row(harness, "Bean")));

    press_with(harness, Modifiers::SHIFT, Key::F10);
    assert!(
        harness
            .get_by_label("Actions for Bean")
            .get_by_role_and_label(Role::MenuItem, "Open")
            .is_focused()
    );
    press(harness, Key::Enter);
    assert_eq!(last_event(harness), "chose bean-open");

    row(harness, "Tomato").click_secondary();
    settle(harness);
    harness
        .get_by_label("Actions for Tomato")
        .get_by_role_and_label(Role::MenuItem, "Remove")
        .click();
    settle(harness);
    assert_eq!(last_event(harness), "chose tomato-remove");
}

fn form_field<'a, S>(
    harness: &'a Harness<'static, S>,
    role: Role,
    label: &'a str,
) -> egui_kittest::Node<'a> {
    harness
        .get_by_role_and_label(Role::Form, "New plant")
        .get_by_role_and_label(role, label)
}

/// Select everything in the focused text field and type `text` over it.
fn retype<S: Busy>(harness: &mut Harness<'static, S>, text: &str) {
    press_with(harness, Modifiers::COMMAND, Key::A);
    harness
        .query_all(By::new())
        .find(|node| node.is_focused())
        .expect("a field has focus")
        .type_text(text);
    settle(harness);
}

#[test]
fn form_inputs_are_labeled_and_reached_by_tab_in_order() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Form");

    form_field(harness, Role::TextInput, "Name");
    form_field(harness, Role::MultilineTextInput, "Notes");
    form_field(harness, Role::CheckBox, "Start indoors");
    let sun = form_field(harness, Role::RadioGroup, "Sun");
    assert_eq!(
        labels(sun.get_all_by_role(Role::RadioButton)),
        ["Full sun", "Partial shade", "Shade"]
    );
    harness.get_by_role_and_label(Role::Label, "Sown on");
    harness.get_by_role_and_label(Role::Label, "Transplant at");
    form_field(harness, Role::Button, "Sown on");
    form_field(harness, Role::Button, "Transplant at, date");
    assert_eq!(
        form_field(harness, Role::Button, "Transplant at, time").value(),
        Some("09:30".into())
    );
    form_field(harness, Role::Button, "Add plant");
    assert!(harness.unnamed_widgets().is_empty());

    form_field(harness, Role::TextInput, "Name").focus();
    settle(harness);
    let mut order = vec![focused(harness).unwrap()];
    for _ in 0..9 {
        press(harness, Key::Tab);
        order.push(focused(harness).unwrap());
    }
    assert_eq!(
        order,
        [
            "Name",
            "Notes",
            "Start indoors",
            "Full sun",
            "Partial shade",
            "Shade",
            "Sown on",
            "Transplant at, date",
            "Transplant at, time",
            "Add plant",
        ]
    );
}

#[test]
fn form_changes_and_submits_reach_the_plugin_with_typed_values() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Form");

    form_field(harness, Role::TextInput, "Name").focus();
    settle(harness);
    retype(harness, "Chard");
    assert_eq!(last_event(harness), "changed name text \"Chard\"");

    let tomorrow = harness
        .state()
        .app()
        .today()
        .tomorrow()
        .unwrap()
        .to_string();
    form_field(harness, Role::Button, "Sown on").click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::Button, "Tomorrow")
        .click();
    settle(harness);
    assert_eq!(last_event(harness), format!("changed sown date {tomorrow}"));

    form_field(harness, Role::Button, "Transplant at, time").click();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "10:15")
        .scroll_to_me();
    settle(harness);
    harness
        .get_by_role_and_label(Role::MenuItemRadio, "10:15")
        .click();
    settle(harness);
    assert_eq!(
        last_event(harness),
        "changed transplant date-time 2026-10-21T10:15:00-04:00"
    );

    form_field(harness, Role::CheckBox, "Start indoors").focus();
    settle(harness);
    press(harness, Key::Space);
    assert_eq!(last_event(harness), "changed indoors checkbox true");
    assert_eq!(
        form_field(harness, Role::CheckBox, "Start indoors")
            .accesskit_node()
            .toggled(),
        Some(Toggled::True)
    );

    form_field(harness, Role::RadioButton, "Partial shade").click();
    settle(harness);
    assert_eq!(last_event(harness), "changed sun choice partial");

    form_field(harness, Role::Button, "Add plant").focus();
    settle(harness);
    press(harness, Key::Enter);
    assert_eq!(
        last_event(harness),
        format!(
            "submitted new-plant: name text \"Chard\", notes multiline \"\", indoors checkbox true, \
             sun choice partial, sown date {tomorrow}, transplant date-time 2026-10-21T10:15:00-04:00"
        )
    );
}

#[test]
fn a_virtual_list_of_ten_thousand_rows_fetches_rows_as_they_scroll_into_view() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Seeds");

    let list = harness.get_by_role_and_label(Role::ListBox, "Seeds");
    let drawn = list.get_all_by_role(Role::ListBoxOption).count();
    assert!((10..100).contains(&drawn), "drew {drawn} rows of 10,000");
    let first = option(harness, "Seed 1");
    assert_eq!(first.accesskit_node().description(), Some("Batch 1".into()));
    assert_eq!(first.accesskit_node().position_in_set(), Some(1));
    assert_eq!(first.accesskit_node().size_of_set(), Some(10_000));

    first.click();
    settle(harness);
    press(harness, Key::End);

    let last = option(harness, "Seed 10000");
    assert!(last.is_focused());
    assert!(is_selected(&last));
    assert_eq!(last.accesskit_node().position_in_set(), Some(10_000));
    // A later fetch returned it.
    assert_ne!(last.accesskit_node().description(), Some("Batch 1".into()));
    assert_eq!(last_event(harness), "selected seed-10000 in seeds");
    assert!(harness.query_by_label("Seed 1").is_none());
    assert!(
        harness
            .get_by_role_and_label(Role::ListBox, "Seeds")
            .get_all_by_role(Role::ListBoxOption)
            .count()
            < 100
    );
}

#[test]
fn a_virtual_list_whose_rows_break_the_rules_shows_why_and_noura_keeps_running() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Broken rows");

    let list = harness.get_by_role_and_label(Role::ListBox, "Broken");
    assert!(list.query_by_role(Role::ListBoxOption).is_none());
    list.get_by_role(Role::Alert)
        .get_by_label("The plugin returned 65 rows when Noura asked for 64.");

    open_page(harness, "Lists");
    option(harness, "North bed").click();
    settle(harness);
    assert_eq!(last_event(harness), "selected north in beds");
}

#[test]
fn a_redraw_with_the_same_node_ids_keeps_selection_focus_and_scroll() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    let redraw = |harness: &mut Ui, page: &str| {
        harness.state_mut().app_mut().send_plugin_event(
            &PluginPlace::Page(page.to_owned()),
            &PluginEvent::Pressed("redraw".into()),
        );
        settle(harness);
        assert_eq!(last_event(harness), "pressed redraw");
    };

    open_page(harness, "Lists");
    option(harness, "South bed").click();
    settle(harness);
    redraw(harness, "plugin:kit:lists");
    assert!(option(harness, "South bed").is_focused());
    assert!(is_selected(&option(harness, "South bed")));

    // A table finds its selected row by ID wherever the redraw put it.
    open_page(harness, "Table");
    row(harness, "Bean").click();
    settle(harness);
    harness.state_mut().app_mut().send_plugin_event(
        &PluginPlace::Page("plugin:kit:table".to_owned()),
        &PluginEvent::Sorted(ColumnPress {
            node: "plants".into(),
            column: "sown".into(),
        }),
    );
    settle(harness);
    assert_eq!(cells(harness)[6], "Bean");
    let bean = row(harness, "Bean");
    assert!(bean.is_focused());
    assert!(is_selected(&bean));
    assert!(!is_selected(&row(harness, "Basil")));

    open_page(harness, "Seeds");
    option(harness, "Seed 1").click();
    settle(harness);
    for _ in 0..40 {
        harness.key_press(Key::ArrowDown);
    }
    settle(harness);
    assert!(option(harness, "Seed 41").is_focused());
    let top = option(harness, "Seed 41").rect().top();
    redraw(harness, "plugin:kit:seeds");
    let seed = option(harness, "Seed 41");
    assert!(seed.is_focused());
    assert!(is_selected(&seed));
    assert_eq!(seed.rect().top(), top);
    assert!(harness.query_by_label("Seed 1").is_none());

    open_page(harness, "Form");
    form_field(harness, Role::TextInput, "Name").focus();
    settle(harness);
    retype(harness, "Ch");
    redraw(harness, "plugin:kit:form");
    let name = form_field(harness, Role::TextInput, "Name");
    assert!(name.is_focused());
    assert_eq!(name.value(), Some("Ch".into()));
}

/// Report the time each frame takes while the Seeds list of 10,000 rows
/// scrolls, its rows coming from the plugin as they appear. It measures
/// egui's layout and tessellation and the plugin's calls on the CPU, not
/// the GPU. CI runs it in release on the macOS arm64 runner:
/// `cargo test -p app-ui --release --test plugin_kit -- --ignored --nocapture`.
#[test]
#[ignore = "a timing report; CI runs it in release on macOS arm64"]
fn virtual_list_scroll_frame_times() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Seeds");
    let row = option(harness, "Seed 1").rect().center();
    harness.hover_at(row);
    settle(harness);

    let mut frames = Vec::new();
    for _ in 0..600 {
        harness.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -240.0),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        });
        let start = Instant::now();
        harness.step();
        frames.push(start.elapsed());
    }

    frames.sort();
    let at = |fraction: f64| frames[((frames.len() - 1) as f64 * fraction) as usize];
    let ms = |duration: Duration| duration.as_secs_f64() * 1000.0;
    println!(
        "plugin virtual list, 10,000 rows, {} scroll frames: p50 {:.3} ms, p95 {:.3} ms, \
         max {:.3} ms",
        frames.len(),
        ms(at(0.5)),
        ms(at(0.95)),
        ms(at(1.0)),
    );
    // The first row stays in the AccessKit tree as the list's tab stop, so
    // look for the second.
    assert!(
        harness.query_by_label("Seed 2").is_none(),
        "the list scrolled"
    );
}

/// Windows on one workspace, drawn by one egui context as the desktop
/// draws its windows, so they share egui's memory. Each frame draws the
/// window `shown` names.
struct Windows {
    windows: Vec<app_ui::NouraUi>,
    shown: usize,
}

type Pair = Harness<'static, Windows>;

struct TwoWindows {
    harness: Pair,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

/// Draw the window `index` until its background work ends.
fn show(harness: &mut Pair, index: usize) {
    harness.state_mut().shown = index;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        harness.step();
        let state = harness.state();
        if !state.windows[state.shown].is_busy() {
            settle(harness);
            return;
        }
        assert!(Instant::now() < deadline, "background work never finished");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A workspace with the kit plugin installed and on, opened at launch in
/// one window, and a second window on it from New window.
fn two_windows(kit: &[u8]) -> TwoWindows {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    create_workspace(app_data.path(), &parent.path().join("Garden"));
    let folder = plugins::folder(parent.path(), &plugins::kit_manifest(), "plugin.wasm", kit);
    install_and_enable(app_data.path(), &folder, "kit");
    let platform = app_core::Platform::current();
    let app = app_core::App::launch_with(app_data.path(), support::FakeSystem::new(platform));
    let first = app_ui::NouraUi::new(app, Box::new(FakePicker::default()));
    let mut builder = Harness::<Windows>::builder()
        .with_size([1000.0, 700.0])
        .with_max_steps(12);
    if platform == app_core::Platform::MacOs {
        builder = builder.allow_missing_glyphs();
    }
    let mut harness = builder.build_ui_state(
        |ui, state: &mut Windows| state.windows[state.shown].ui(ui),
        Windows {
            windows: vec![first],
            shown: 0,
        },
    );
    show(&mut harness, 0);
    let second = harness.state_mut().windows[0]
        .app_mut()
        .new_window()
        .expect("the workspace is open");
    harness.state_mut().windows.push(app_ui::NouraUi::new(
        second,
        Box::new(FakePicker::default()),
    ));
    TwoWindows {
        harness,
        _folders: (app_data, parent),
    }
}

#[test]
fn each_window_keeps_its_own_selection_menu_and_typing_on_a_page() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut two = two_windows(&kit);
    let harness = &mut two.harness;
    open_page(harness, "Lists");
    option(harness, "North bed").click_secondary();
    settle(harness);
    assert!(is_selected(&option(harness, "North bed")));
    assert!(harness.query_by_label("Actions for North bed").is_some());

    show(harness, 1);
    open_page(harness, "Lists");
    assert!(!is_selected(&option(harness, "North bed")));
    assert!(harness.query_by_label("Actions for North bed").is_none());

    show(harness, 0);
    assert!(is_selected(&option(harness, "North bed")));
    assert!(harness.query_by_label("Actions for North bed").is_some());
    press(harness, Key::Escape);
    open_page(harness, "Form");
    form_field(harness, Role::Button, "Sown on").click();
    settle(harness);
    // The open date picker belongs to this window.
    harness.get_by_role_and_label(Role::Button, "Today");

    show(harness, 1);
    open_page(harness, "Form");
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Today")
            .is_none()
    );
    let sown = form_field(harness, Role::Button, "Sown on").value();
    assert_eq!(sown.as_deref().unwrap_or_default(), "");

    show(harness, 0);
    harness.get_by_role_and_label(Role::Button, "Today");
    harness.get_by_role_and_label(Role::Button, "Today").click();
    settle(harness);
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Today")
            .is_none()
    );
    assert_eq!(
        form_field(harness, Role::Button, "Sown on")
            .value()
            .as_deref(),
        Some("Today")
    );
}

#[test]
fn a_menu_whose_row_a_redraw_takes_away_closes_and_gives_the_keyboard_back() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut two = two_windows(&kit);
    let harness = &mut two.harness;
    open_page(harness, "Lists");
    option(harness, "North bed").click();
    settle(harness);
    press_with(harness, Modifiers::SHIFT, Key::F10);
    assert!(harness.query_by_label("Actions for North bed").is_some());

    // The other window takes the row away while the menu is open here.
    show(harness, 1);
    open_page(harness, "Lists");
    harness
        .get_by_role_and_label(Role::Button, "Remove first bed")
        .click();
    settle(harness);
    assert_eq!(last_event(harness), "pressed trim");

    show(harness, 0);
    assert!(harness.query_by_label("Actions for North bed").is_none());
    assert!(harness.query_by_label("North bed").is_none());
    let south = option(harness, "South bed");
    assert!(south.is_focused());
    assert!(is_selected(&south));
    assert_eq!(last_event(harness), "selected south in beds");
    // The list takes its keys again.
    press(harness, Key::ArrowDown);
    assert_eq!(last_event(harness), "selected herbs in beds");
    press_with(harness, Modifiers::SHIFT, Key::F10);
    assert!(harness.query_by_label("Actions for Herb spiral").is_some());
}

#[test]
fn a_virtual_lists_selection_follows_its_row_when_rows_come_in_above_it() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Seeds");
    option(harness, "Seed 2").click();
    settle(harness);
    assert_eq!(last_event(harness), "selected seed-2 in seeds");

    harness.state_mut().app_mut().send_plugin_event(
        &PluginPlace::Page("plugin:kit:seeds".to_owned()),
        &PluginEvent::Pressed("insert".into()),
    );
    settle(harness);
    assert_eq!(last_event(harness), "pressed insert");
    // Seed 2 moved from the second row to the fifth.
    assert_eq!(
        option(harness, "Seed 2").accesskit_node().position_in_set(),
        Some(5)
    );
    assert!(is_selected(&option(harness, "Seed 2")));
    assert!(!is_selected(&option(harness, "New seed 2")));

    // The list's stop in the Tab order is the selected row, which selects
    // nothing new as it takes the keyboard back.
    press_with(harness, Modifiers::SHIFT, Key::Tab);
    assert!(!option(harness, "Seed 2").is_focused());
    press(harness, Key::Tab);
    assert!(option(harness, "Seed 2").is_focused());
    assert_eq!(last_event(harness), "pressed insert");
}

#[test]
fn a_table_row_whose_first_cell_is_blank_is_named_by_its_next_cell() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    // A plant added without a name has a blank first cell.
    open_page(harness, "Form");
    form_field(harness, Role::Button, "Add plant").click();
    settle(harness);
    assert!(last_event(harness).starts_with("submitted new-plant: name text \"\""));

    open_page(harness, "Table");
    assert_eq!(row(harness, "Pots").get_all_by_role(Role::Cell).count(), 3);
    // Each row of plants has a name; the header row holds column headers.
    let table = harness.get_by_role_and_label(Role::Table, "Plants");
    let names: Vec<String> = table
        .get_all_by_role(Role::Row)
        .filter(|row| row.query_all_by_role(Role::ColumnHeader).next().is_none())
        .map(|row| row.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(names, ["Pots", "Basil", "Bean", "Tomato"]);
}

/// Type `text` wherever the keyboard is.
fn type_in(harness: &mut Ui, text: &str) {
    harness
        .input_mut()
        .events
        .push(Event::Text(text.to_owned()));
    settle(harness);
}

/// The options the listbox `label` shows now, under each heading.
fn sections(harness: &Ui, label: &str) -> Vec<(String, Vec<String>)> {
    harness
        .get_by_role_and_label(Role::ListBox, label)
        .get_all_by_role(Role::Group)
        .map(|group| {
            (
                group.accesskit_node().label().unwrap_or_default(),
                labels(group.get_all_by_role(Role::ListBoxOption)),
            )
        })
        .collect()
}

#[test]
fn a_grouped_picker_filters_its_sections_and_picks_from_the_keyboard() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    open_page(harness, "Pickers");

    let picker = harness.get_by_role_and_label(Role::ComboBox, "Crop");
    assert_eq!(picker.accesskit_node().value().as_deref(), Some("Bean"));
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Crop")
            .is_none()
    );
    picker.click();
    settle(harness);

    // The search field takes the keyboard, and screen readers follow the
    // highlight, which starts on the chosen option. Only the rows in view
    // draw: the 600 seeds start under the other sections.
    harness.get_by_role_and_label(Role::TextInput, "Search crops");
    assert_eq!(focused(harness).as_deref(), Some("Bean"));
    let shown = sections(harness, "Crop");
    assert_eq!(
        shown[..3],
        [
            (
                "Recent".to_owned(),
                vec!["Basil".to_owned(), "Bean".to_owned()]
            ),
            (
                "Vegetables".to_owned(),
                vec!["Bean".to_owned(), "Carrot".to_owned(), "Pea".to_owned()]
            ),
            (
                "Herbs".to_owned(),
                vec!["Basil".to_owned(), "Dill".to_owned()]
            ),
        ]
    );
    assert!(
        harness
            .query_by_role_and_label(Role::ListBoxOption, "Seed 600")
            .is_none()
    );
    // Every row of the chosen option shows it chosen, and a recent row
    // names its section.
    let beans: Vec<_> = harness
        .get_all_by_role_and_label(Role::ListBoxOption, "Bean")
        .collect();
    assert_eq!(beans.len(), 2);
    assert!(beans.iter().all(is_selected));
    assert_eq!(
        beans[0].accesskit_node().description().as_deref(),
        Some("Vegetables")
    );
    assert!(!is_selected(
        &harness.get_by_role_and_label(Role::ListBoxOption, "Carrot")
    ));
    assert!(harness.unnamed_widgets().is_empty());

    // Down moves the highlight on, and Return picks it.
    press(harness, Key::ArrowDown);
    press(harness, Key::ArrowDown);
    assert_eq!(focused(harness).as_deref(), Some("Carrot"));
    press(harness, Key::Enter);
    assert_eq!(last_event(harness), "changed crop choice carrot");
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Crop")
            .is_none()
    );
    let picker = harness.get_by_role_and_label(Role::ComboBox, "Crop");
    assert_eq!(picker.accesskit_node().value().as_deref(), Some("Carrot"));
    assert!(picker.is_focused());

    // Typing filters across sections, by label, detail or heading.
    picker.click();
    settle(harness);
    type_in(harness, "herb");
    assert_eq!(
        sections(harness, "Crop"),
        [
            ("Recent".to_owned(), vec!["Basil".to_owned()]),
            (
                "Herbs".to_owned(),
                vec!["Basil".to_owned(), "Dill".to_owned()]
            ),
        ]
    );
    type_in(harness, " di");
    assert_eq!(
        sections(harness, "Crop"),
        [("Herbs".to_owned(), vec!["Dill".to_owned()])]
    );
    press(harness, Key::Enter);
    assert_eq!(last_event(harness), "changed crop choice dill");

    // A row far down the list shows once the search finds it, and a
    // click picks it.
    harness
        .get_by_role_and_label(Role::ComboBox, "Crop")
        .click();
    settle(harness);
    type_in(harness, "seed 600");
    harness
        .get_by_role_and_label(Role::ListBoxOption, "Seed 600")
        .click();
    settle(harness);
    assert_eq!(last_event(harness), "changed crop choice seed-600");

    // Escape closes the popup and sends nothing.
    harness
        .get_by_role_and_label(Role::ComboBox, "Crop")
        .click();
    settle(harness);
    press(harness, Key::ArrowDown);
    press(harness, Key::Escape);
    assert!(
        harness
            .query_by_role_and_label(Role::ListBox, "Crop")
            .is_none()
    );
    assert_eq!(last_event(harness), "changed crop choice seed-600");
    assert!(
        harness
            .get_by_role_and_label(Role::ComboBox, "Crop")
            .is_focused()
    );
}
