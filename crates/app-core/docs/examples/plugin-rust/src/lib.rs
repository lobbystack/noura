use plugin_sdk::{Node, Page, Plugin, View, workspace};

struct SamplePlugin;

impl Plugin for SamplePlugin {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: "main".into(),
            title: "Sample".into(),
        }]
    }

    fn sidebar(_page: String) -> Vec<Node> {
        let mut view = View::panel("sb-root", Some("Notes"));
        let list = view.list(View::ROOT, "sb-list", "Notes");
        if let Ok(entries) = workspace::list_entries() {
            for entry in entries.into_iter().flatten() {
                if entry.kind == workspace::EntryKind::File && entry.path.ends_with(".md") {
                    let title = entry
                        .path
                        .rsplit('/')
                        .next()
                        .unwrap_or(&entry.path)
                        .trim_end_matches(".md");
                    view.item(list, &format!("sb-{}", entry.path), title, None);
                }
            }
        }
        view.into_nodes()
    }

    fn render(_page: String) -> Vec<Node> {
        let mut view = View::panel("root", Some("Sample"));
        view.text(View::ROOT, "info", "Pick a note from the sidebar.");
        view.into_nodes()
    }
}

plugin_sdk::export!(SamplePlugin);
