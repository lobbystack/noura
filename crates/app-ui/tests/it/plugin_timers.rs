//! A plugin's page that asks to be drawn again each second does while the
//! window shows it, and stays as it was while another page shows.

use crate::support;
use std::time::{Duration, Instant};

use app_ui::NouraUi;
use egui::accesskit::Role;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use support::{FakePicker, harness, kit::open_page, plugins, settle};

/// How often the Ticking page says it was drawn.
fn drawn(harness: &Harness<'static, NouraUi>) -> u32 {
    let label = harness.get_by_label_contains("Drawn ");
    let text = label
        .accesskit_node()
        .value()
        .or(label.accesskit_node().label());
    let text = text.expect("the page counts");
    text.strip_prefix("Drawn ").unwrap().parse().unwrap()
}

/// Draw the frames the window asks for during `time`.
fn run_for(harness: &mut Harness<'static, NouraUi>, time: Duration) {
    let until = Instant::now() + time;
    while Instant::now() < until {
        harness.step();
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_page_that_asks_draws_each_second_only_while_it_shows() {
    let Some(ticker) = plugins::built("ticker_plugin") else {
        return;
    };
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    support::create_workspace(app_data.path(), &parent.path().join("Garden"));
    let manifest = plugins::kit_manifest().replace("\"kit\"", "\"ticker\"");
    let folder = plugins::folder(parent.path(), &manifest, "plugin.wasm", &ticker);
    plugins::install_and_enable(app_data.path(), &folder, "ticker");
    let mut harness: Harness<'static, NouraUi> = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);

    open_page(&mut harness, "Ticking");
    let before = drawn(&harness);
    run_for(&mut harness, Duration::from_millis(1500));
    assert_eq!(drawn(&harness), before, "it didn't ask yet");

    harness.get_by_role_and_label(Role::Button, "Start").click();
    settle(&mut harness);
    let started = drawn(&harness);
    run_for(&mut harness, Duration::from_millis(2500));
    let after = drawn(&harness);
    assert!(after > started, "it draws by itself: {started} {after}");
    assert!(after <= started + 3, "once a second: {started} {after}");

    open_page(&mut harness, "Still");
    let still = drawn(&harness);
    run_for(&mut harness, Duration::from_millis(2500));
    assert_eq!(drawn(&harness), still, "a page that asks for nothing");
    open_page(&mut harness, "Ticking");
    let back = drawn(&harness);
    assert!(back <= after + 2, "it waited while hidden: {after} {back}");
}
