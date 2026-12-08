//! The Links plugin in a running app, installed from the folder its crate
//! ships with the build that `crates/plugin-sdk/build-plugins.sh` makes,
//! and helpers that read its page.

use app_core::{App, PluginEvent, Target, ViewKind, ViewNode};

use super::{
    plugins::{self, PluginFolder},
    tasks::find,
};

/// The Links page.
pub const PAGE: &str = "plugin:links:links";

/// The Links plugin's manifest, as its crate ships it.
pub const MANIFEST: &str = include_str!("../../../../plugins/links/plugin.toml");

/// The Links plugin's folder with `manifest`, or `None` when it isn't
/// built.
pub fn folder_with(manifest: &str) -> Option<PluginFolder> {
    plugins::built("links_plugin")
        .map(|component| PluginFolder::new(manifest, "links_plugin.wasm", &component))
}

/// The Links plugin installed and turned on in `app`'s workspace, with
/// `manifest`, and its page drawn, or `None` when it isn't built. The
/// folder lasts as long as the guard.
pub fn with_links_manifest(app: &mut App, manifest: &str) -> Option<PluginFolder> {
    let folder = folder_with(manifest)?;
    plugins::install_and_enable(app, folder.path(), "links");
    plugins::wait_until(app, "the Links page shows", |app| {
        app.plugin_view(PAGE).is_some()
    });
    if let Some(Err(problem)) = app.plugin_view(PAGE) {
        panic!("the Links page doesn't draw: {problem}");
    }
    Some(folder)
}

/// The Links plugin as its crate ships it, installed and on.
pub fn with_links(app: &mut App) -> Option<PluginFolder> {
    with_links_manifest(app, MANIFEST)
}

/// The page's view, which must draw.
pub fn page(app: &App) -> app_core::View {
    app.plugin_view(PAGE)
        .expect("the Links page shows")
        .expect("the Links page draws")
}

/// The page once `done` holds for its root.
pub fn page_when(app: &mut App, what: &str, done: impl Fn(&ViewNode) -> bool) -> app_core::View {
    plugins::wait_until(app, what, |app| {
        app.plugin_view(PAGE)
            .and_then(Result::ok)
            .is_some_and(|view| done(view.root()))
    });
    page(app)
}

/// The page once its title names `title`.
pub fn page_for(app: &mut App, title: &str) -> app_core::View {
    page_when(app, &format!("the Links page shows {title}"), |root| {
        heading(root, "title").is_some_and(|(text, _)| text == title)
    })
}

/// The text and detail of the heading `id` under `root`.
pub fn heading(root: &ViewNode, id: &str) -> Option<(String, Option<String>)> {
    match &find(root, id)?.kind {
        ViewKind::Heading { text, detail, .. } => Some((text.clone(), detail.clone())),
        _ => None,
    }
}

/// The label and detail of each item of the list `id` under `root`.
pub fn rows(root: &ViewNode, id: &str) -> Vec<(String, Option<String>)> {
    let Some(list) = find(root, id) else {
        return Vec::new();
    };
    list.children
        .iter()
        .filter_map(|item| match &item.kind {
            ViewKind::Item { label, detail, .. } => Some((label.clone(), detail.clone())),
            _ => None,
        })
        .collect()
}

/// The labels of the items of the list `id` under `root`.
pub fn labels(root: &ViewNode, id: &str) -> Vec<String> {
    rows(root, id).into_iter().map(|(label, _)| label).collect()
}

/// The text of the text node `id` under `root`.
pub fn text(root: &ViewNode, id: &str) -> Option<String> {
    match &find(root, id)?.kind {
        ViewKind::Text(text) => Some(text.clone()),
        _ => None,
    }
}

/// The label of the button `id` under `root`.
pub fn button(root: &ViewNode, id: &str) -> Option<String> {
    match &find(root, id)?.kind {
        ViewKind::Button { label } => Some(label.clone()),
        _ => None,
    }
}

/// Open the item `item` of the list `list`, as a click does, and wait for
/// the plugin.
pub fn open_row(app: &mut App, list: &str, item: &str) {
    let target = Target {
        node: list.to_owned(),
        item: item.to_owned(),
    };
    app.send_plugin_event(PAGE, &PluginEvent::Activated(target));
    super::settle(app);
}

/// Press the button `id` and wait for the plugin.
pub fn press(app: &mut App, id: &str) {
    app.press_plugin_button(PAGE, id);
    super::settle(app);
}
