//! The Graph plugin: a page that shows the workspace's files as dots and
//! the links between them as lines. The plugin says which files show and
//! what kind each is; Noura places the dots and draws them.
//!
//! It keeps one setting in the workspace: the kinds the legend turned off.

mod picture;
mod words;

use std::{cell::RefCell, collections::BTreeSet};

use plugin_sdk::{
    Event, Icon, Node, Page, Plugin, View,
    config::{self, Scope},
    links,
    locale::{self, Lang},
};

use words::Words;

struct Graph;

/// The page's ID, and the ID of the graph in it.
const PAGE: &str = "graph";
const GRAPH: &str = "graph";

/// The setting that lists the kinds that don't show.
const HIDDEN: &str = "hidden";

thread_local! {
    /// The kinds turned off, when they couldn't be saved: the legend keeps
    /// working in a workspace you can only read.
    static UNSAVED: RefCell<Option<BTreeSet<String>>> = const { RefCell::new(None) };
}

fn hidden() -> BTreeSet<String> {
    if let Some(unsaved) = UNSAVED.with_borrow(Clone::clone) {
        return unsaved;
    }
    let settings = config::load_object(Scope::Workspace).unwrap_or_default();
    listed(settings.get(HIDDEN))
}

fn listed(setting: Option<&serde_json::Value>) -> BTreeSet<String> {
    let kinds = setting.and_then(serde_json::Value::as_array);
    kinds
        .into_iter()
        .flatten()
        .filter_map(|kind| kind.as_str().map(str::to_owned))
        .collect()
}

/// Show the dots of `kind`, or leave them out.
fn show(kind: &str, shown: bool) {
    let change = |hidden: &mut BTreeSet<String>| {
        if shown {
            hidden.remove(kind);
        } else {
            hidden.insert(kind.to_owned());
        }
    };
    let saved = config::update(Scope::Workspace, |settings| {
        let mut hidden = listed(settings.get(HIDDEN));
        change(&mut hidden);
        settings.insert(HIDDEN.to_owned(), hidden.into_iter().collect());
    });
    let unsaved = saved.is_err().then(|| {
        let mut hidden = hidden();
        change(&mut hidden);
        hidden
    });
    UNSAVED.set(unsaved);
}

fn draw(lang: Lang) -> Vec<Node> {
    let words = Words(lang);
    let mut view = View::panel("page", Some(words.title()));
    let Ok(graph) = links::every() else {
        let failed = view.empty_state(View::ROOT, "failed", words.failed(), None, None);
        view.button(failed, "retry", words.retry());
        return view.into_nodes();
    };
    if graph.files.is_empty() {
        view.empty_state(
            View::ROOT,
            "empty",
            words.empty(),
            Some(words.empty_detail()),
            Some(Icon::Note),
        );
        return view.into_nodes();
    }
    if graph.cut {
        view.text(View::ROOT, "cut", &words.cut(graph.files.len()));
    } else if graph.links.is_empty() {
        view.text(View::ROOT, "hint", words.no_links_hint());
    }
    let picture = picture::picture(graph, &hidden(), words);
    if view.graph(GRAPH, words.title(), &picture).is_err() {
        let mut view = View::panel("page", Some(words.title()));
        let failed = view.empty_state(View::ROOT, "failed", words.failed(), None, None);
        view.button(failed, "retry", words.retry());
        return view.into_nodes();
    }
    view.into_nodes()
}

impl Plugin for Graph {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: PAGE.to_owned(),
            title: Words(locale::lang()).title().to_owned(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        draw(locale::lang())
    }

    fn handle_event(_page: String, event: Event) {
        // Noura draws the page again after every event, which is all the
        // button to try again needs.
        if let Event::Checked(check) = event
            && check.node == GRAPH
        {
            show(&check.item, check.checked);
        }
    }
}

plugin_sdk::export!(Graph);
