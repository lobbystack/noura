//! The title bar row across the window: the window's buttons, the
//! workspace switcher, the sidebar toggle, the tabs and the side panel
//! toggle, on macOS, Windows and Linux, through AccessKit.

use crate::{renders, support};
use app_core::Platform;
use egui::{Theme, accesskit::Role, vec2};
use egui_kittest::kittest::Queryable;
use support::{
    scenes::{self, Draw, Scene, Ui},
    settle,
};

/// The size of the window the snapshots draw, in points.
const SNAPSHOT_SIZE: [f32; 2] = [1440.0, 900.0];

/// The platforms' names in the snapshots' file names.
fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::MacOs => "macos",
        Platform::Windows => "windows",
        Platform::Linux => "linux",
    }
}

/// The studio with three notes open in tabs, Website relaunch showing.
fn studio_with_tabs(platform: Platform, how: Draw) -> Ui {
    let Scene { mut harness, .. } = scenes::studio_on(platform, how);
    harness.set_size(vec2(SNAPSHOT_SIZE[0], SNAPSHOT_SIZE[1]));
    settle(&mut harness);
    for name in [
        "Design",
        "Meeting notes",
        "Type specimens",
        "Website relaunch",
    ] {
        harness
            .get_by_role_and_label(Role::TreeItem, name)
            .click_modifiers(egui::Modifiers::COMMAND);
        settle(&mut harness);
    }
    harness
}

/// Save the window as `name`, with the buttons AppKit draws on macOS.
fn save(harness: &mut Ui, platform: Platform, name: &str) {
    renders::leave(harness);
    let mut image = harness.render().expect("the window renders");
    if platform == Platform::MacOs {
        renders::paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
    }
    renders::write_png(&image, name);
}

/// The full window on each platform with the sidebar shown and hidden,
/// in light and dark, and the switcher's menu open in light: 15 PNG files
/// among the renders, to compare with the design's images.
#[test]
#[ignore = "draws the window to PNG files, which needs a GPU"]
fn snapshots() {
    for platform in [Platform::MacOs, Platform::Windows, Platform::Linux] {
        let name = platform_name(platform);
        for theme in [Theme::Light, Theme::Dark] {
            let mut harness = studio_with_tabs(platform, Draw::Window { theme, gpu: true });
            let theme_name = renders::theme_name(theme);
            save(
                &mut harness,
                platform,
                &format!("title-bar-{name}-sidebar-{theme_name}"),
            );
            harness.state_mut().app_mut().toggle_sidebar();
            settle(&mut harness);
            save(
                &mut harness,
                platform,
                &format!("title-bar-{name}-no-sidebar-{theme_name}"),
            );
            if theme == Theme::Light {
                harness.state_mut().app_mut().toggle_sidebar();
                settle(&mut harness);
                harness
                    .get_by_role_and_label(Role::Button, "Workspace: Studio")
                    .click();
                settle(&mut harness);
                let mut image = harness.render().expect("the window renders");
                if platform == Platform::MacOs {
                    renders::paint_window_buttons(&mut image, harness.ctx.pixels_per_point());
                }
                renders::write_png(&image, &format!("title-bar-{name}-menu-{theme_name}"));
            }
        }
    }
}
