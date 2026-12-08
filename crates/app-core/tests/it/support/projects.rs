//! The Projects plugin in a running app, installed from the folder its
//! crate ships with the build that `crates/plugin-sdk/build-plugins.sh`
//! makes, and helpers that read its sidebar, full-page workspace, and a
//! project's note inspector panel.

use app_core::{
    App, Field, InputValue, PluginEvent, PluginNaming, PluginPlace, TabId, Target, ViewKind,
    ViewNode,
};

use super::{
    plugins::{self, PluginFolder},
    tasks::find,
};

/// The Projects page.
pub const PAGE: &str = "plugin:projects:projects";

/// The Projects plugin's manifest, as its crate ships it.
pub const MANIFEST: &str = include_str!("../../../../plugins/projects/plugin.toml");

/// The Projects plugin's folder, or `None` when it isn't built.
pub fn folder() -> Option<PluginFolder> {
    plugins::built("projects_plugin")
        .map(|component| PluginFolder::new(MANIFEST, "projects_plugin.wasm", &component))
}

/// The Projects plugin installed and turned on in `app`'s workspace, with
/// its page and sidebar drawn, or `None` when it isn't built. The folder
/// lasts as long as the guard.
pub fn with_projects(app: &mut App) -> Option<PluginFolder> {
    let folder = folder()?;
    plugins::install_and_enable(app, folder.path(), "projects");
    plugins::wait_until(app, "the Projects page shows", |app| {
        app.plugin_frame().page(PAGE).cloned().is_some()
    });
    if let Some(Err(problem)) = app.plugin_frame().page(PAGE).cloned() {
        panic!("the Projects page doesn't draw: {problem}");
    }
    if let Some(Err(problem)) = app.plugin_frame().sidebar(PAGE).cloned() {
        panic!("the Projects sidebar doesn't draw: {problem}");
    }
    Some(folder)
}

/// A project's file with `properties` as frontmatter lines and `body`.
pub fn project_file(suffix: &str, properties: &str, body: &str) -> Vec<u8> {
    format!(
        "---\nid: project_{suffix}\ntype: project\n{properties}created: 2026-10-01T10:00:00Z\n\
         updated: 2026-10-01T10:00:00Z\n---\n{body}"
    )
    .into_bytes()
}

/// The page's view, which must draw.
pub fn page(app: &App) -> app_core::View {
    app.plugin_frame()
        .page(PAGE)
        .cloned()
        .expect("the Projects page shows")
        .expect("the Projects page draws")
}

/// The Projects page once it shows `node`.
pub fn page_with(app: &mut App, node: &str) -> app_core::View {
    plugins::wait_until(app, &format!("the Projects page shows {node}"), |app| {
        app.plugin_frame()
            .page(PAGE)
            .cloned()
            .and_then(Result::ok)
            .is_some_and(|view| find(view.root(), node).is_some())
    });
    page(app)
}

/// The Projects sidebar view, which must draw.
pub fn sidebar(app: &App) -> app_core::View {
    app.plugin_frame()
        .sidebar(PAGE)
        .cloned()
        .expect("the Projects sidebar shows")
        .expect("the Projects sidebar draws")
}

/// Each item of the list `list` under `root`: its node ID, label and
/// detail.
pub fn items(root: &ViewNode, list: &str) -> Vec<(String, String, Option<String>)> {
    let Some(list) = find(root, list) else {
        return Vec::new();
    };
    list.children
        .iter()
        .filter_map(|item| match &item.kind {
            ViewKind::Item { label, detail, .. } => {
                Some((item.id.clone(), label.clone(), detail.clone()))
            }
            _ => None,
        })
        .collect()
}

/// The projects the sidebar lists, as (label, detail).
pub fn listed(app: &App) -> Vec<(String, Option<String>)> {
    let Some(view) = app
        .plugin_frame()
        .sidebar(PAGE)
        .cloned()
        .and_then(Result::ok)
    else {
        return Vec::new();
    };
    items(view.root(), "sidebar-projects")
        .into_iter()
        .map(|(_, label, detail)| (label, detail))
        .collect()
}

/// The text of the text node `id` under `root`.
pub fn text_of(root: &ViewNode, id: &str) -> Option<String> {
    match &find(root, id)?.kind {
        ViewKind::Text(text) => Some(text.clone()),
        _ => None,
    }
}

/// Send `event` to the page and wait for the plugin to draw.
pub fn send(app: &mut App, event: PluginEvent) {
    app.send_plugin_event(&PluginPlace::Page(PAGE.to_owned()), &event);
    super::settle(app);
}

/// Send `event` to the sidebar and wait for the plugin to draw.
pub fn send_sidebar(app: &mut App, event: PluginEvent) {
    app.send_plugin_event(&PluginPlace::Sidebar(PAGE.to_owned()), &event);
    super::settle(app);
}

/// Select `project_id` in the Projects sidebar.
pub fn select_project(app: &mut App, project_id: &str) {
    send_sidebar(
        app,
        PluginEvent::Selected(Target {
            node: "sidebar-projects".to_owned(),
            item: project_id.to_owned(),
        }),
    );
}

/// Switch the Projects page to `tab` (`"board"`, `"list"`, or `"files"`).
pub fn switch_tab(app: &mut App, tab: &str) {
    send(
        app,
        PluginEvent::Changed(Field {
            node: "project-view".to_owned(),
            value: InputValue::Choice(Some(tab.to_owned())),
        }),
    );
}

/// Open the name field and name the new project `name`, as Enter does.
/// Uses the sidebar button when projects already exist, or the page header
/// button on the empty Projects page.
pub fn name_new_project(app: &mut App, name: &str) {
    if app.plugin_frame().sidebar(PAGE).cloned().is_some() {
        send_sidebar(app, PluginEvent::Pressed("sidebar-new-project".to_owned()));
        send_sidebar(
            app,
            PluginEvent::Named(PluginNaming {
                node: "sidebar-new-project-name".to_owned(),
                name: name.to_owned(),
            }),
        );
    } else {
        app.send_plugin_event(
            &PluginPlace::Page(PAGE.to_owned()),
            &PluginEvent::Pressed("new-project".to_owned()),
        );
        super::settle(app);
        send(
            app,
            PluginEvent::Named(PluginNaming {
                node: "new-project-name".to_owned(),
                name: name.to_owned(),
            }),
        );
    }
}

/// The panel the Projects plugin draws for the project open in `tab`,
/// once it shows one that holds `node`.
pub fn panel_with(app: &mut App, tab: TabId, node: &str) -> app_core::View {
    plugins::wait_until(app, &format!("the project's panel shows {node}"), |app| {
        app.plugin_panel(tab)
            .and_then(Result::ok)
            .is_some_and(|view| find(view.root(), node).is_some())
    });
    app.plugin_panel(tab).unwrap().unwrap()
}

/// The panel the Projects plugin draws for the project open in `tab` now.
pub fn panel(app: &App, tab: TabId) -> app_core::View {
    app.plugin_panel(tab)
        .expect("the project has a plugin panel")
        .expect("the panel draws")
}

/// Send `event` to the panel of the project open in `tab` and wait for the
/// plugin to draw.
pub fn send_panel(app: &mut App, tab: TabId, event: PluginEvent) {
    app.send_plugin_event(&PluginPlace::Panel(tab), &event);
    super::settle(app);
}

/// Each column of the Projects page's board: its node ID, label and its
/// cards' labels, top to bottom.
pub fn board(app: &App) -> Vec<(String, String, Vec<String>)> {
    let view = page(app);
    let Some(board) = find(view.root(), "board") else {
        return Vec::new();
    };
    board
        .children
        .iter()
        .filter_map(|column| {
            let ViewKind::BoardColumn { label } = &column.kind else {
                return None;
            };
            let cards = column
                .children
                .iter()
                .filter_map(|card| match &card.kind {
                    ViewKind::Card { label, .. } => Some(label.clone()),
                    _ => None,
                })
                .collect();
            Some((column.id.clone(), label.clone(), cards))
        })
        .collect()
}
