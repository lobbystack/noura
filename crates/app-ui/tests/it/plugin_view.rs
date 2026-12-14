//! The widget kit that draws plugins' views decides every distance in
//! them: a plugin names a layout, never a gap.

use crate::support;
use app_ui::theme::{self, Spacing};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use support::{
    kit::{open_page, opened},
    plugins, settle,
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
