//! A plugin built against `noura:plugin@0.1.1` with Noura 0.8.0's SDK,
//! which draws a picker with a color for each option.
//!
//! `urgency.wasm` beside it is that build. Don't rebuild it with a newer
//! SDK. `README.md` says how it was built.

use plugin_sdk::{Color, Event, Node, Page, Plugin, View};

struct Urgency;

impl Plugin for Urgency {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: "urgency".into(),
            title: "Urgency".into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        let mut view = View::panel("root", Some("Urgency"));
        view.picker(
            View::ROOT,
            "urgency",
            "Urgency",
            &[
                ("high", "High", Some(Color::Red)),
                ("low", "Low", Some(Color::Blue)),
            ],
            Some("high"),
        );
        view.into_nodes()
    }

    fn handle_event(_page: String, _event: Event) {}
}

plugin_sdk::export!(Urgency);
