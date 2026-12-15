//! The title bar row across the window: the window's buttons, the
//! workspace switcher, the sidebar toggle, the tabs and the side panel
//! toggle, on macOS, Windows and Linux, through AccessKit.

use crate::{renders, support};
use app_core::Platform;
use app_ui::{WindowControl, WindowControls};
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Theme, accesskit::Role, pos2, vec2};
use egui_kittest::kittest::{By, NodeT, Queryable};
use support::{
    create_workspace, harness_edge_to_edge,
    scenes::{self, Draw, Scene, Ui},
    settle,
};

/// The title bar row's height.
const ROW: f32 = 36.0;

const ALL: [Platform; 3] = [Platform::MacOs, Platform::Windows, Platform::Linux];

/// A window on `platform` drawn edge to edge, with the workspace `name`
/// open and its notes One and Two open in tabs, One showing.
struct Window {
    harness: Ui,
    _folders: (tempfile::TempDir, tempfile::TempDir),
}

fn window_named(platform: Platform, name: &str) -> Window {
    let app_data = tempfile::tempdir().unwrap();
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join(name);
    create_workspace(app_data.path(), &folder);
    for note in ["One.md", "Two.md"] {
        std::fs::write(folder.join(note), b"x").unwrap();
    }
    let mut harness = harness_edge_to_edge(app_data.path(), platform);
    settle(&mut harness);
    for note in ["Two", "One"] {
        harness
            .get_by_role_and_label(Role::TreeItem, note)
            .click_modifiers(Modifiers::COMMAND);
        settle(&mut harness);
    }
    Window {
        harness,
        _folders: (app_data, parent),
    }
}

fn window(platform: Platform) -> Window {
    window_named(platform, "Garden")
}

fn rect_of(harness: &Ui, role: Role, label: &str) -> Rect {
    harness.get_by_role_and_label(role, label).rect()
}

fn switcher(harness: &Ui) -> Rect {
    harness
        .query_all(By::new().role(Role::Button).predicate(|node| {
            node.label()
                .is_some_and(|label| label.starts_with("Workspace: "))
        }))
        .next()
        .expect("the switcher shows")
        .rect()
}

fn toggle_sidebar(harness: &mut Ui) {
    harness.state_mut().app_mut().toggle_sidebar();
    settle(harness);
}

/// The labels of the controls in the title bar row, in AccessKit's order.
fn row_labels(harness: &Ui) -> Vec<String> {
    harness
        .query_all(By::new().predicate(|node| {
            matches!(node.role(), Role::Button | Role::Tab)
                && node.label().is_some()
                && node
                    .bounding_box()
                    .is_some_and(|rect| rect.y1 as f32 <= ROW && rect.y0 >= 0.0)
        }))
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect()
}

/// Where `label` sits in `labels`.
fn place(labels: &[String], label: &str) -> usize {
    labels
        .iter()
        .position(|shown| shown == label)
        .unwrap_or_else(|| panic!("{label} isn't in the row: {labels:?}"))
}

/// The row spans the window, the rail and the sidebar start under it,
/// and every control in it fits in its 36 points.
#[test]
fn one_row_across_the_window() {
    for platform in ALL {
        let Window { harness, .. } = window(platform);
        let window = harness.ctx.viewport_rect();
        let rail = rect_of(&harness, Role::Navigation, "Pages");
        assert_eq!(rail.top(), ROW, "{platform:?}");
        let files = rect_of(&harness, Role::Button, "Files");
        assert!(files.top() > ROW, "{platform:?}");
        let switcher = switcher(&harness);
        let toggle = rect_of(&harness, Role::Button, "Hide sidebar");
        let side = rect_of(&harness, Role::Button, "Show side panel");
        for control in [switcher, toggle, side] {
            assert!(
                control.top() >= 0.0 && control.bottom() <= ROW,
                "{platform:?}: {control:?}"
            );
        }
        // Its controls reach to the window's end.
        assert!(side.right() >= window.right() - 8.0 - 90.0, "{platform:?}");
    }
}

/// The row's controls, in the order a screen reader reads them, with the
/// sidebar shown and hidden; and its icon buttons are 32 points square.
#[test]
fn row_order() {
    for platform in ALL {
        let Window { mut harness, .. } = window(platform);
        let labels = row_labels(&harness);
        let order = [
            place(&labels, "Workspace: Garden"),
            place(&labels, "Hide sidebar"),
            place(&labels, "Back"),
            place(&labels, "Two"),
            place(&labels, "One"),
            place(&labels, "New tab"),
            place(&labels, "Show side panel"),
        ];
        assert!(order.is_sorted(), "{platform:?}: {labels:?}");
        for label in ["Hide sidebar", "Show side panel"] {
            assert_eq!(
                rect_of(&harness, Role::Button, label).size(),
                vec2(32.0, 32.0),
                "{platform:?}"
            );
        }

        toggle_sidebar(&mut harness);
        let labels = row_labels(&harness);
        let order = [
            place(&labels, "Show sidebar"),
            place(&labels, "Workspace: Garden"),
            place(&labels, "Back"),
            place(&labels, "New tab"),
            place(&labels, "Show side panel"),
        ];
        assert!(order.is_sorted(), "{platform:?}: {labels:?}");
        assert_eq!(
            rect_of(&harness, Role::Button, "Show sidebar").size(),
            vec2(32.0, 32.0)
        );
    }
}

/// On Linux the window's buttons sit at the ends the desktop's layout
/// names: before everything with `close,minimize,maximize:`, after
/// everything with `:minimize,maximize,close`.
#[test]
fn linux_layouts() {
    use WindowControl::{Close, Maximize, Minimize};
    let Window { mut harness, .. } = window(Platform::Linux);
    harness
        .state_mut()
        .set_window_controls(Some(WindowControls {
            start: vec![],
            end: vec![Minimize, Maximize, Close],
        }));
    settle(&mut harness);
    let labels = row_labels(&harness);
    assert!(place(&labels, "Show side panel") < place(&labels, "Minimize"));
    assert!(place(&labels, "Minimize") < place(&labels, "Close"));
    let side = rect_of(&harness, Role::Button, "Show side panel");
    let minimize = rect_of(&harness, Role::Button, "Minimize");
    assert_eq!(minimize.left() - side.right(), 8.0);

    harness
        .state_mut()
        .set_window_controls(Some(WindowControls {
            start: vec![Close, Minimize, Maximize],
            end: vec![],
        }));
    settle(&mut harness);
    let labels = row_labels(&harness);
    assert!(place(&labels, "Close") < place(&labels, "Workspace: Garden"));
    // The switcher starts 8 after the buttons: 7 from the edge, three
    // 34-point targets 3 apart.
    let reach = 7.0 + 3.0 * 34.0 + 2.0 * 3.0;
    assert_eq!(switcher(&harness).left(), reach + 8.0);
    toggle_sidebar(&mut harness);
    assert_eq!(
        rect_of(&harness, Role::Button, "Show sidebar").left(),
        reach + 8.0
    );
    // With no buttons on the right, the side panel toggle ends 8 from the
    // window's edge.
    let window = harness.ctx.viewport_rect();
    let side = rect_of(&harness, Role::Button, "Show side panel");
    assert_eq!(window.right() - side.right(), 8.0);
}

/// On macOS the switcher starts 16 after the zoom button, which ends at
/// 60, and so does the sidebar toggle with the sidebar hidden.
#[test]
fn gap_after_the_lights() {
    let lights = app_ui::window_buttons(1.0);
    assert_eq!(lights.center, pos2(34.0, 18.0));
    assert_eq!(lights.pitch, 20.0);
    let zoom_end = lights.center.x + lights.pitch + 6.0;
    assert_eq!(zoom_end, 60.0);

    let Window { mut harness, .. } = window(Platform::MacOs);
    assert_eq!(switcher(&harness).left(), zoom_end + 16.0);
    toggle_sidebar(&mut harness);
    let toggle = rect_of(&harness, Role::Button, "Show sidebar");
    assert_eq!(toggle.left(), zoom_end + 16.0);
    assert_eq!(switcher(&harness).left(), toggle.right() + 4.0);
}

/// The lights sit where AppKit puts them across at every zoom, and on
/// the row's middle down.
#[test]
fn the_lights_keep_appkit_s_places() {
    for zoom in [0.5, 0.8, 1.0, 1.5, 2.0] {
        let lights = app_ui::window_buttons(zoom);
        assert_eq!(lights.center.x, 34.0, "{zoom}");
        assert_eq!(lights.center.y, 18.0 * zoom, "{zoom}");
        assert_eq!(lights.pitch, 20.0, "{zoom}");
    }
}

/// On Windows and Linux the switcher starts 8 from the window's edge, so
/// its square, 6 inside it, centers on the rail's icons; with the sidebar
/// hidden the toggle takes that place.
#[test]
fn switcher_aligns() {
    for platform in [Platform::Windows, Platform::Linux] {
        let Window { mut harness, .. } = window(platform);
        let switcher_rect = switcher(&harness);
        assert_eq!(switcher_rect.left(), 8.0, "{platform:?}");
        let square_center = switcher_rect.left() + 6.0 + 10.0;
        let files = harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .get_by_role_and_label(Role::Link, "Files")
            .rect();
        assert_eq!(square_center, files.center().x, "{platform:?}");
        toggle_sidebar(&mut harness);
        let toggle = rect_of(&harness, Role::Button, "Show sidebar");
        assert_eq!(toggle.center().x, files.center().x, "{platform:?}");
    }
}

/// With the sidebar shown, the switcher fills its zone up to 4 before the
/// toggle, 32 high; hidden, it takes its contents' width.
#[test]
fn switcher_fills_the_zone() {
    for platform in ALL {
        let Window { mut harness, .. } = window(platform);
        let switcher_rect = switcher(&harness);
        let toggle = rect_of(&harness, Role::Button, "Hide sidebar");
        assert_eq!(switcher_rect.height(), 32.0, "{platform:?}");
        assert_eq!(toggle.left() - switcher_rect.right(), 4.0, "{platform:?}");
        assert_eq!(switcher_rect.center().y, ROW / 2.0, "{platform:?}");

        toggle_sidebar(&mut harness);
        let hidden = switcher(&harness);
        assert_eq!(hidden.height(), 32.0, "{platform:?}");
        // The square, its name and the chevron: far narrower than the
        // zone, and no wider than 200.
        assert!(hidden.width() < switcher_rect.width(), "{platform:?}");
        assert!(hidden.width() <= 200.0, "{platform:?}");
        assert!(
            hidden.width() > 6.0 + 20.0 + 6.0 + 16.0 + 12.0 + 8.0,
            "{platform:?}"
        );
    }
}

/// A long name doesn't push the chevron or the toggle out: the switcher
/// keeps its zone, and with the sidebar hidden it stops at 200.
#[test]
fn chevron_at_the_end() {
    let name = "A workspace whose name runs on and on, far past the sidebar's width";
    assert!(name.len() >= 60);
    let Window { mut harness, .. } = window_named(Platform::Linux, name);
    let label = format!("Workspace: {name}");
    let shown = rect_of(&harness, Role::Button, &label);
    let toggle = rect_of(&harness, Role::Button, "Hide sidebar");
    assert_eq!(toggle.left() - shown.right(), 4.0);
    toggle_sidebar(&mut harness);
    let hidden = rect_of(&harness, Role::Button, &label);
    assert_eq!(hidden.width(), 200.0);
}

/// The switcher's menu opens under it, 4 below, with its left edge on the
/// switcher's.
#[test]
fn menu_opens_downward() {
    for platform in ALL {
        let Window { mut harness, .. } = window(platform);
        let switcher_rect = switcher(&harness);
        harness
            .get_by_role_and_label(Role::Button, "Workspace: Garden")
            .click();
        settle(&mut harness);
        let items: Vec<Rect> = harness
            .get_all_by_role(Role::MenuItem)
            .map(|item| item.rect())
            .collect();
        assert!(!items.is_empty(), "{platform:?}");
        let top = items.iter().map(Rect::top).fold(f32::INFINITY, f32::min);
        let left = items.iter().map(Rect::left).fold(f32::INFINITY, f32::min);
        assert!(top >= switcher_rect.bottom() + 4.0, "{platform:?}: {top}");
        // The menu's frame starts on the switcher's left edge, and its
        // rows 4 inside its hairline ring.
        assert_eq!(left, switcher_rect.left() + 1.0 + 4.0, "{platform:?}");
        harness.get_by_role_and_label(Role::MenuItem, "Open folder\u{2026}");
        harness.get_by_role_and_label(Role::MenuItem, "New workspace\u{2026}");
    }
}

/// The toggle sits 8 before the sidebar's end at any width, and the tabs
/// start 8 after it, as you resize the sidebar. With the sidebar hidden,
/// the toggle, the switcher and the tabs follow one another.
#[test]
fn toggle_and_tabs_follow_the_sidebar() {
    let Window { mut harness, .. } = window(Platform::Linux);
    let follows = |harness: &Ui, zone_end: f32| {
        let toggle = rect_of(harness, Role::Button, "Hide sidebar");
        assert_eq!(toggle.right(), zone_end - 8.0, "{zone_end}");
        let back = rect_of(harness, Role::Button, "Back");
        assert_eq!(back.left(), zone_end + 8.0, "{zone_end}");
    };
    // The sidebar starts 224 wide, after the rail's 48.
    follows(&harness, 48.0 + 224.0);
    for _ in 0..4 {
        harness.get_by_role(Role::Splitter).increment_accesskit();
        settle(&mut harness);
    }
    let edge = harness
        .get_by_role(Role::Splitter)
        .rect()
        .center()
        .x
        .round();
    assert!(edge > 48.0 + 224.0, "the sidebar didn't widen: {edge}");
    follows(&harness, edge);

    toggle_sidebar(&mut harness);
    let toggle = rect_of(&harness, Role::Button, "Show sidebar");
    let switcher_rect = switcher(&harness);
    let back = rect_of(&harness, Role::Button, "Back");
    assert_eq!(toggle.left(), 8.0);
    assert_eq!(switcher_rect.left() - toggle.right(), 4.0);
    assert_eq!(back.left() - switcher_rect.right(), 8.0);
}

/// Nothing sits at the sidebar's foot: Search and Settings stay in the
/// rail.
#[test]
fn sidebar_has_no_bottom_row() {
    let Window { harness, .. } = window(Platform::Linux);
    let window = harness.ctx.viewport_rect();
    let foot = Rect::from_min_max(
        pos2(48.0, window.bottom() - 48.0),
        pos2(48.0 + 224.0, window.bottom()),
    );
    let controls: Vec<String> = harness
        .query_all(By::new().predicate(|node| {
            node.role() == Role::Button
                && node.bounding_box().is_some_and(|rect| {
                    foot.intersects(Rect::from_min_max(
                        pos2(rect.x0 as f32, rect.y0 as f32),
                        pos2(rect.x1 as f32, rect.y1 as f32),
                    ))
                })
        }))
        .map(|node| node.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(controls, Vec::<String>::new());
    let search = rect_of(&harness, Role::Button, "Search");
    let settings = rect_of(&harness, Role::Button, "Settings");
    assert!(search.right() <= 48.0 && settings.right() <= 48.0);
}

/// Whether the last frame asked to move the window.
fn moves_window(harness: &Ui) -> bool {
    harness.output().viewport_output.values().any(|viewport| {
        viewport
            .commands
            .iter()
            .any(|command| matches!(command, egui::ViewportCommand::StartDrag))
    })
}

/// Press at `at` and drag 12 points right. Returns whether a frame asked
/// to move the window.
fn drags_window(harness: &mut Ui, at: Pos2) -> bool {
    let mut moved = false;
    harness.event(Event::PointerMoved(at));
    harness.step();
    harness.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    moved |= moves_window(harness);
    for step in 1..=4 {
        harness.event(Event::PointerMoved(at + vec2(3.0 * step as f32, 0.0)));
        harness.step();
        moved |= moves_window(harness);
    }
    harness.event(Event::PointerButton {
        pos: at + vec2(12.0, 0.0),
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.step();
    settle(harness);
    moved
}

/// The row's empty parts move the window: the 16 after the macOS lights,
/// the 4 before the sidebar toggle, the 16 between the toggle and the
/// first tab, and the tab row's empty end. Its controls don't.
#[test]
fn empty_parts_move_the_window() {
    let Window { mut harness, .. } = window(Platform::MacOs);
    let y = ROW / 2.0;
    let switcher_rect = switcher(&harness);
    let toggle = rect_of(&harness, Role::Button, "Hide sidebar");
    let new_tab = rect_of(&harness, Role::Button, "New tab");
    let side = rect_of(&harness, Role::Button, "Show side panel");
    for (gap, at) in [
        ("after the lights", pos2(switcher_rect.left() - 8.0, y)),
        ("before the toggle", pos2(toggle.left() - 2.0, y)),
        ("after the toggle", pos2(toggle.right() + 8.0, y)),
        (
            "the tab row's end",
            pos2((new_tab.right() + side.left()) / 2.0, y),
        ),
    ] {
        assert!(drags_window(&mut harness, at), "{gap}");
    }
    assert!(!drags_window(&mut harness, switcher_rect.center()));
    assert!(!drags_window(&mut harness, toggle.center()));
}

/// In full screen the lights go, and the switcher starts 8 from the edge.
#[test]
fn full_screen_frees_the_lights() {
    let Window { mut harness, .. } = window(Platform::MacOs);
    harness
        .input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .fullscreen = Some(true);
    settle(&mut harness);
    assert_eq!(switcher(&harness).left(), 8.0);
    toggle_sidebar(&mut harness);
    assert_eq!(rect_of(&harness, Role::Button, "Show sidebar").left(), 8.0);
}

/// Zoomed out, the row shrinks but the lights don't, and the switcher
/// still starts 16 points of the screen after them.
#[test]
fn switcher_clears_the_lights_when_zoomed() {
    let Window { mut harness, .. } = window(Platform::MacOs);
    harness.state_mut().app_mut().zoom_out();
    settle(&mut harness);
    let zoom = harness.ctx.zoom_factor();
    assert!(zoom < 1.0, "{zoom}");
    // In the window's points, the lights end at 60 / zoom.
    let left = switcher(&harness).left();
    assert!(
        (left - (60.0 / zoom + 16.0)).abs() < 0.01,
        "{left} at {zoom}"
    );
}

/// The size of the window the snapshots draw, in points.
const SNAPSHOT_SIZE: [f32; 2] = [1440.0, 900.0];

/// The platforms' names in the snapshots' file names.
fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::MacOs => "macos",
        Platform::Windows => "windows",
        Platform::Linux => "linux",
        Platform::Ios => "ios",
        Platform::Android => "android",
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
