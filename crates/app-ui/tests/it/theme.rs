//! The theme follows the system appearance.

use crate::support;
use app_ui::theme::Palette;
use editor_egui::palette::contrast_ratio;
use editor_egui::{Editor, MdConfig};
use egui::Theme;
use egui_kittest::Harness;
use support::{FakePicker, harness};

#[test]
fn the_window_follows_the_system_appearance() {
    let app_data = tempfile::tempdir().unwrap();
    let mut harness = harness(app_data.path(), FakePicker::default());

    for (system, palette) in [
        (Theme::Dark, Palette::dark()),
        (Theme::Light, Palette::light()),
        (Theme::Dark, Palette::dark()),
    ] {
        harness.input_mut().system_theme = Some(system);
        harness.run();

        assert_eq!(harness.ctx.theme(), system);
        let dark = system == Theme::Dark;
        let visuals = harness.ctx.global_style().visuals.clone();
        assert_eq!(visuals.panel_fill, palette.background);
        assert_eq!(visuals.window_fill, palette.popover);
        assert_ne!(palette.surface, palette.popover);
        assert_eq!(visuals.window_shadow, app_ui::theme::modal_shadow(dark));
        assert_eq!(visuals.popup_shadow, app_ui::theme::popup_shadow(dark));
        assert_eq!(visuals.widgets.inactive.fg_stroke.color, palette.foreground);
    }
}

/// Noura's UI type scale: 12, 14 and 16 px text.
#[test]
fn the_type_scale_keeps_the_legacy_values() {
    let app_data = tempfile::tempdir().unwrap();
    let harness = harness(app_data.path(), FakePicker::default());
    let style = harness.ctx.global_style();

    let size = |text: egui::TextStyle| style.text_styles[&text].size;
    assert_eq!(size(egui::TextStyle::Small), 12.0);
    assert_eq!(size(egui::TextStyle::Body), 14.0);
    assert_eq!(size(egui::TextStyle::Button), 14.0);
    assert_eq!(size(egui::TextStyle::Heading), 16.0);
}

/// The spacing scale is the one adopted on 2026-12-13: ten values, named
/// by value, and the desktop's roles on top of them.
#[test]
fn the_spacing_scale_is_the_adopted_one() {
    use app_ui::theme::*;
    assert_eq!(
        [
            SPACE_0, SPACE_2, SPACE_4, SPACE_6, SPACE_8, SPACE_12, SPACE_16, SPACE_24, SPACE_32,
            SPACE_48,
        ],
        [0.0, 2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0]
    );
    assert_eq!(HAIRLINE, 1.0);
    let roles = Spacing::DESKTOP;
    assert_eq!(roles.gap_tight, 2.0);
    assert_eq!(roles.gap_icon, 6.0);
    assert_eq!(roles.gap_inline, 8.0);
    assert_eq!(roles.gap_stack, 8.0);
    assert_eq!(roles.gap_section, 24.0);
    assert_eq!(roles.inset_popover, 4.0);
    assert_eq!(roles.inset_row, 8.0);
    assert_eq!(roles.inset_panel, 16.0);
    assert_eq!(roles.inset_page, 24.0);
}

/// egui's own widgets space themselves by the roles, in both appearances
/// and after the roles change.
#[test]
fn egui_spacing_comes_from_the_roles() {
    use app_ui::theme::{self, CONTROL_HEIGHT, ICON_SMALL, Spacing};
    let app_data = tempfile::tempdir().unwrap();
    let harness = harness(app_data.path(), FakePicker::default());
    let check = |style: &egui::Style, roles: Spacing| {
        let spacing = &style.spacing;
        assert_eq!(
            spacing.item_spacing,
            egui::vec2(roles.gap_inline, roles.gap_stack)
        );
        assert_eq!(
            spacing.menu_margin,
            egui::Margin::same(roles.inset_popover as i8)
        );
        assert_eq!(
            spacing.window_margin,
            egui::Margin::same(roles.inset_panel as i8)
        );
        assert_eq!(spacing.menu_spacing, roles.gap_tight);
        assert_eq!(spacing.icon_spacing, roles.gap_icon);
        // 12 across, and the height a 20-point icon leaves in a control.
        assert_eq!(spacing.button_padding, egui::vec2(12.0, 6.0));
        assert_eq!(
            spacing.interact_size,
            egui::vec2(CONTROL_HEIGHT, CONTROL_HEIGHT)
        );
        assert_eq!(spacing.indent, ICON_SMALL + roles.gap_icon);
    };
    for theme in [Theme::Light, Theme::Dark] {
        check(&harness.ctx.style_of(theme), Spacing::DESKTOP);
    }
    assert_eq!(theme::spacing(&harness.ctx), Spacing::DESKTOP);

    let roomy = Spacing {
        gap_inline: 12.0,
        gap_stack: 16.0,
        gap_icon: 8.0,
        ..Spacing::DESKTOP
    };
    theme::set_spacing(&harness.ctx, roomy);
    for theme in [Theme::Light, Theme::Dark] {
        check(&harness.ctx.style_of(theme), roomy);
    }
    assert_eq!(theme::spacing(&harness.ctx), roomy);
}

/// Noura's own background sits behind a note, so the editor's code colors
/// must read on that.
#[test]
fn every_code_color_reads_on_noura_s_background() {
    const CODE: &str = "```rust\n// a comment\nstruct Point;\nfn main() {\n    \
                        let total = 42;\n    let name = \"text\";\n}\n```\n";
    for (theme, palette) in [
        (Theme::Light, Palette::light()),
        (Theme::Dark, Palette::dark()),
    ] {
        let mut harness = Harness::builder()
            .with_size(egui::vec2(800.0, 600.0))
            .with_theme(theme)
            .with_context_setup(|ctx| {
                app_ui::theme::install(ctx);
                editor_egui::register_font_system(ctx, editor_egui::fonts::default_font_database());
            })
            .build_ui_state(
                |ui, editor: &mut Option<Editor>| {
                    editor
                        .get_or_insert_with(|| Editor::new(ui.ctx(), CODE, MdConfig::default()))
                        .show(ui);
                },
                None,
            );
        harness.run_steps(3);
        assert_eq!(
            harness.ctx.global_style().visuals.panel_fill,
            palette.background
        );

        let spans = harness.state().as_ref().unwrap().painted_spans();
        for token in ["comment", "struct", "main", "Point", "42", "text"] {
            let color = spans
                .iter()
                .find(|span| span.glyphs && span.text.contains(token))
                .and_then(|span| span.color)
                .unwrap_or_else(|| panic!("{token} drew nothing"));
            assert!(
                contrast_ratio(color, palette.background).passes_normal_text(),
                "{token} in {color:?} on {:?}",
                palette.background
            );
        }
    }
}
