//! The widget kit that draws plugins' views decides every distance in
//! them: a plugin names a layout, never a gap.

use crate::support;
use app_ui::theme::{self, Spacing};
use egui::{Key, accesskit::Role};
use egui_kittest::kittest::Queryable;
use support::{
    FakePicker, harness,
    kit::{Ui, last_event, open_page, opened},
    plugins, press, settle, wait_until,
};

/// Spacing roles none of which matches the desktop's or another role's.
const ODD: Spacing = Spacing {
    gap_tight: 3.0,
    gap_icon: 5.0,
    gap_inline: 19.0,
    gap_stack: 13.0,
    gap_section: 29.0,
    inset_popover: 7.0,
    inset_row: 11.0,
    inset_panel: 17.0,
    inset_page: 23.0,
};

/// The gap between two buttons in a row of them, and between the page's
/// stacked nodes, under the roles `roles`.
fn gaps(roles: Spacing) -> Option<(f32, f32)> {
    let kit = plugins::built("kit_plugin")?;
    let mut opened = opened(&kit);
    let harness = &mut opened.harness;
    theme::set_spacing(&harness.ctx, roles);
    open_page(harness, "Lists");
    settle(harness);
    let redraw = harness.get_by_role_and_label(Role::Button, "Redraw").rect();
    let trim = harness
        .get_by_role_and_label(Role::Button, "Remove first bed")
        .rect();
    let last = harness.get_by_label_contains("Last event").rect();
    let beds = harness.get_by_role_and_label(Role::ListBox, "Beds").rect();
    Some((trim.left() - redraw.right(), beds.top() - last.bottom()))
}

/// Each gap the kit draws follows its role: with every role changed, a
/// row of buttons sits `gap_inline` apart and the page's nodes stack
/// `gap_stack` apart.
#[test]
fn layout_uses_roles() {
    let Some(desktop) = gaps(Spacing::DESKTOP) else {
        return;
    };
    let odd = gaps(ODD).unwrap();
    assert_eq!(
        desktop,
        (Spacing::DESKTOP.gap_inline, Spacing::DESKTOP.gap_stack)
    );
    assert_eq!(odd, (ODD.gap_inline, ODD.gap_stack));
}

/// A plugin can place the run's location chip and the composer's chip,
/// but pressing them sends the plugin nothing: only Noura's controls
/// move runs or pick places.
#[test]
fn host_nodes_keep_their_events() {
    let Some(kit) = plugins::built("kit_plugin") else {
        return;
    };
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("Garden");
    support::create_workspace(app_data.path(), &root);
    let run = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8b";
    let (path, text) = support::orbs::record(
        run,
        "Tidy the garden",
        "succeeded",
        false,
        &support::orbs::days_ago(1),
    );
    support::orbs::write_file(&root, &path, &text);
    let folder = plugins::folder(parent.path(), &plugins::kit_manifest(), "plugin.wasm", &kit);
    plugins::install_and_enable(app_data.path(), &folder, "kit");
    let mut harness: Ui = harness(app_data.path(), FakePicker::default());
    settle(&mut harness);
    open_page(&mut harness, "Host");
    assert_eq!(last_event(&harness), "none");

    let chip = format!(
        "Where it runs: {}",
        app_core::copy::this_device(app_core::Platform::current())
    );
    wait_until(&mut harness, |harness| {
        harness
            .query_by_role_and_label(Role::Button, &chip)
            .is_some()
    });
    {
        let chip = harness.get_by_role_and_label(Role::Button, &chip);
        chip.click();
    }
    settle(&mut harness);
    harness.get_by_role_and_label(
        Role::MenuItem,
        app_core::copy::this_device(app_core::Platform::current()),
    );
    press(&mut harness, Key::Escape);
    assert_eq!(last_event(&harness), "none");

    {
        let composer = harness.get_by_role_and_label(Role::ComboBox, "Where it runs");
        composer.click();
    }
    settle(&mut harness);
    harness.get_by_role_and_label(
        Role::MenuItem,
        app_core::copy::this_device(app_core::Platform::current()),
    );
    press(&mut harness, Key::Escape);
    assert_eq!(last_event(&harness), "none");

    // The plugin's own button still reaches it.
    harness.get_by_role_and_label(Role::Button, "Mine").click();
    settle(&mut harness);
    assert_eq!(last_event(&harness), "pressed mine");
}
