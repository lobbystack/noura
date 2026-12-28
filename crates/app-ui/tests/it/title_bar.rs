//! The title bar row across the window: the window's buttons, the
//! sidebar toggle, the tabs and the side panel toggle, on macOS,
//! Windows and Linux, through AccessKit.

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
        let search = rect_of(&harness, Role::Button, "Search");
        let toggle = rect_of(&harness, Role::Button, "Hide sidebar");
        let new_btn = rect_of(&harness, Role::Button, "New");
        let side = rect_of(&harness, Role::Button, "Show side panel");
        for control in [toggle, new_btn, side] {
            assert!(
                control.top() >= 0.0 && control.bottom() <= ROW,
                "{platform:?}: {control:?}"
            );
        }
        assert!(
            switcher.top() > ROW && switcher.right() <= 48.0,
            "{platform:?}: {switcher:?}"
        );
        assert!(
            search.top() > ROW && search.left() > 48.0,
            "{platform:?}: {search:?}"
        );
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
            place(&labels, "Hide sidebar"),
            place(&labels, "New"),
            place(&labels, "Back"),
            place(&labels, "Two"),
            place(&labels, "One"),
            place(&labels, "New tab"),
            place(&labels, "Show side panel"),
        ];
        assert!(order.is_sorted(), "{platform:?}: {labels:?}");
        assert!(
            !labels.iter().any(|label| label.starts_with("Workspace: ")),
            "{platform:?}: {labels:?}"
        );
        for label in ["Hide sidebar", "New", "Show side panel"] {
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
            place(&labels, "New"),
            place(&labels, "Back"),
            place(&labels, "New tab"),
            place(&labels, "Show side panel"),
        ];
        assert!(order.is_sorted(), "{platform:?}: {labels:?}");
        assert!(
            !labels.iter().any(|label| label.starts_with("Workspace: ")),
            "{platform:?}: {labels:?}"
        );
        for label in ["Show sidebar", "New"] {
            assert_eq!(
                rect_of(&harness, Role::Button, label).size(),
                vec2(32.0, 32.0)
            );
        }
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
    assert!(place(&labels, "Close") < place(&labels, "Hide sidebar"));
    // The sidebar toggle starts 8 after the buttons: 7 from the edge,
    // three 34-point targets 3 apart.
    let reach = 7.0 + 3.0 * 34.0 + 2.0 * 3.0;
    assert_eq!(
        rect_of(&harness, Role::Button, "Hide sidebar").left(),
        reach + 8.0
    );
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

/// On macOS the sidebar toggle starts 16 after the zoom button, which
/// ends at 60, whether the sidebar is shown or hidden.
#[test]
fn gap_after_the_lights() {
    let lights = app_ui::window_buttons(1.0);
    assert_eq!(lights.center, pos2(34.0, 18.0));
    assert_eq!(lights.pitch, 20.0);
    let zoom_end = lights.center.x + lights.pitch + 6.0;
    assert_eq!(zoom_end, 60.0);

    let Window { mut harness, .. } = window(Platform::MacOs);
    assert_eq!(
        rect_of(&harness, Role::Button, "Hide sidebar").left(),
        zoom_end + 16.0
    );
    toggle_sidebar(&mut harness);
    let toggle = rect_of(&harness, Role::Button, "Show sidebar");
    let new_btn = rect_of(&harness, Role::Button, "New");
    assert_eq!(toggle.left(), zoom_end + 16.0);
    assert_eq!(new_btn.left(), toggle.right() + 4.0);
    assert_eq!(
        rect_of(&harness, Role::Button, "Back").left(),
        new_btn.right() + 8.0
    );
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

/// On Windows and Linux the sidebar toggle starts 8 from the window's
/// edge and centers on the rail's icons whether the sidebar is shown or
/// hidden; the workspace switcher at the rail's foot centers there too.
#[test]
fn toggle_and_switcher_align() {
    for platform in [Platform::Windows, Platform::Linux] {
        let Window { mut harness, .. } = window(platform);
        let files = harness
            .get_by_role_and_label(Role::Navigation, "Pages")
            .get_by_role_and_label(Role::Link, "Files")
            .rect();
        let hide = rect_of(&harness, Role::Button, "Hide sidebar");
        assert_eq!(hide.left(), 8.0, "{platform:?}");
        assert_eq!(hide.center().x, files.center().x, "{platform:?}");
        let switcher_rect = switcher(&harness);
        assert_eq!(switcher_rect.center().x, files.center().x, "{platform:?}");
        toggle_sidebar(&mut harness);
        let show = rect_of(&harness, Role::Button, "Show sidebar");
        assert_eq!(show.left(), 8.0, "{platform:?}");
        assert_eq!(show.center().x, files.center().x, "{platform:?}");
    }
}

/// The switcher stays a 32-point square at the foot of the rail, even
/// with a long workspace name or the sidebar hidden.
#[test]
fn switcher_stays_square_in_the_rail() {
    let long = "A workspace whose name runs on and on, far past the sidebar's width";
    for platform in ALL {
        let Window { mut harness, .. } = window_named(platform, long);
        let shown = switcher(&harness);
        assert_eq!(shown.size(), vec2(32.0, 32.0), "{platform:?}");
        assert_eq!(shown.left(), 8.0, "{platform:?}");
        assert!(shown.right() <= 48.0, "{platform:?}");
        toggle_sidebar(&mut harness);
        let hidden = switcher(&harness);
        assert_eq!(hidden, shown, "{platform:?}");
    }
}

/// The switcher's menu opens to the right of the rail, aligned with the
/// switcher's bottom edge.
#[test]
fn menu_opens_beside_the_rail() {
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
        let left = items.iter().map(Rect::left).fold(f32::INFINITY, f32::min);
        let bottom = items
            .iter()
            .map(Rect::bottom)
            .fold(f32::NEG_INFINITY, f32::max);
        let window = harness.ctx.viewport_rect();
        assert!(left >= switcher_rect.right() + 4.0, "{platform:?}: {left}");
        assert!(
            bottom <= window.bottom() && bottom <= switcher_rect.bottom(),
            "{platform:?}: {bottom} vs {switcher_rect:?}"
        );
        harness.get_by_role_and_label(Role::MenuItem, "Open folder\u{2026}");
        harness.get_by_role_and_label(Role::MenuItem, "New workspace\u{2026}");
    }
}

/// The toggle stays anchored at the row's start while the New button and
/// tabs follow the sidebar's end as you resize it. With the sidebar hidden,
/// New sits 4 after the toggle and tabs start 8 after New.
#[test]
fn toggle_and_tabs_follow_the_sidebar() {
    let Window { mut harness, .. } = window(Platform::Linux);
    let follows = |harness: &Ui, zone_end: f32| {
        let toggle = rect_of(harness, Role::Button, "Hide sidebar");
        let new_btn = rect_of(harness, Role::Button, "New");
        let search = rect_of(harness, Role::Button, "Search");
        assert_eq!(toggle.left(), 8.0, "{zone_end}");
        assert_eq!(new_btn.right(), zone_end - 4.0, "{zone_end}");
        assert_eq!(new_btn.center().x + 8.0, search.right(), "{zone_end}");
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
    let new_btn = rect_of(&harness, Role::Button, "New");
    let back = rect_of(&harness, Role::Button, "Back");
    assert_eq!(toggle.left(), 8.0);
    assert_eq!(new_btn.left() - toggle.right(), 4.0);
    assert_eq!(back.left() - new_btn.right(), 8.0);
}

/// Nothing sits at the sidebar's foot: the workspace switcher and
/// Settings stay in the rail, and Search sits at the top of the sidebar.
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
    let switcher_rect = switcher(&harness);
    let settings = rect_of(&harness, Role::Button, "Settings");
    assert!(switcher_rect.right() <= 48.0 && settings.right() <= 48.0);
    let search = rect_of(&harness, Role::Button, "Search");
    // The 28 px search bar sits 8 px under the row.
    assert_eq!(search.top(), ROW + 8.0);
    assert!(search.left() > 48.0 && search.right() <= 48.0 + 224.0);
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
/// the empty stretch between the sidebar toggle and the first tab, and
/// the tab row's empty end. Its controls don't.
#[test]
fn empty_parts_move_the_window() {
    let Window { mut harness, .. } = window(Platform::MacOs);
    let y = ROW / 2.0;
    let toggle = rect_of(&harness, Role::Button, "Hide sidebar");
    let new_btn = rect_of(&harness, Role::Button, "New");
    let back = rect_of(&harness, Role::Button, "Back");
    let new_tab = rect_of(&harness, Role::Button, "New tab");
    let side = rect_of(&harness, Role::Button, "Show side panel");
    for (gap, at) in [
        ("after the lights", pos2(toggle.left() - 8.0, y)),
        (
            "between the toggle and the New button",
            pos2((toggle.right() + new_btn.left()) / 2.0, y),
        ),
        (
            "the tab row's end",
            pos2((new_tab.right() + side.left()) / 2.0, y),
        ),
    ] {
        assert!(drags_window(&mut harness, at), "{gap}");
    }
    assert!(!drags_window(&mut harness, toggle.center()));
    assert!(!drags_window(&mut harness, new_btn.center()));
    let _ = back;
}

/// Clicking the sidebar top-right New button opens a menu below it with Note,
/// Escape closes it, and choosing Note creates a new note.
#[test]
fn new_button_menu_opens_closes_on_escape_and_creates_note() {
    // `..` would delete the folder the note goes in.
    let Window {
        mut harness,
        _folders,
    } = window(Platform::MacOs);
    let new_btn = rect_of(&harness, Role::Button, "New");
    harness.get_by_role_and_label(Role::Button, "New").click();
    settle(&mut harness);

    let menu = harness.get_by_role_and_label(Role::Menu, "New");
    let note_item = menu.get_by_role_and_label(Role::MenuItem, "Note");
    assert!(note_item.rect().top() >= new_btn.bottom());

    harness.key_press(egui::Key::Escape);
    settle(&mut harness);
    assert!(harness.query_by_role_and_label(Role::Menu, "New").is_none());

    harness.get_by_role_and_label(Role::Button, "New").click();
    settle(&mut harness);
    harness
        .get_by_role_and_label(Role::Menu, "New")
        .get_by_role_and_label(Role::MenuItem, "Note")
        .click();
    settle(&mut harness);
    assert!(harness.query_by_role_and_label(Role::Menu, "New").is_none());
    assert!(
        harness
            .state()
            .app()
            .tabs()
            .iter()
            .any(|tab| tab.title() == "Untitled")
    );
}

/// In full screen the lights go, and the sidebar toggle starts 8 from
/// the edge.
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
    assert_eq!(rect_of(&harness, Role::Button, "Hide sidebar").left(), 8.0);
    toggle_sidebar(&mut harness);
    assert_eq!(rect_of(&harness, Role::Button, "Show sidebar").left(), 8.0);
}

/// Zoomed out, the row shrinks but the lights don't, and the sidebar
/// toggle still starts 16 points of the screen after them.
#[test]
fn toggle_clears_the_lights_when_zoomed() {
    let Window { mut harness, .. } = window(Platform::MacOs);
    harness.state_mut().app_mut().zoom_out();
    settle(&mut harness);
    let zoom = harness.ctx.zoom_factor();
    assert!(zoom < 1.0, "{zoom}");
    // In the window's points, the lights end at 60 / zoom.
    let left = rect_of(&harness, Role::Button, "Hide sidebar").left();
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
