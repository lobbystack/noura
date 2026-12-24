//! A plugin built against `noura:plugin@0.1.0` with Noura 0.7.1's SDK.
//!
//! `pins.wasm` beside it is that build, and the tests load the file, so
//! they show that an installed plugin keeps working without a rebuild.
//! Don't rebuild it with a newer SDK. `README.md` says how it was built.

use plugin_sdk::{
    Event, Node, ObjectType, Page, Plugin, Tool, View, clock,
    objects::{self, NewObject},
    workspace,
};

struct Pins;

fn add(title: &str) -> Result<String, String> {
    objects::create(&NewObject {
        object_type: "pin".into(),
        title: title.into(),
        body: String::new(),
        properties: "{}".into(),
        path: None,
    })
    .map(|pin| pin.path)
    .map_err(|error| format!("{error:?}"))
}

fn count() -> String {
    match objects::list("pin") {
        Ok(pins) => format!("Pins: {}", pins.len()),
        Err(error) => format!("{error:?}"),
    }
}

impl Plugin for Pins {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: "pins".into(),
            title: "Pins".into(),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        let mut view = View::panel("root", Some("Pins"));
        view.text(View::ROOT, "count", &count());
        let read = workspace::list_entries().is_ok() && clock::now().instant.ends_with('Z');
        view.text(View::ROOT, "read", &format!("Reads: {read}"));
        view.button(View::ROOT, "add", "Add");
        view.into_nodes()
    }

    fn handle_event(_page: String, event: Event) {
        if matches!(event, Event::Pressed(node) if node == "add") {
            let _ = add("From the page");
        }
    }

    fn object_types() -> Vec<ObjectType> {
        vec![ObjectType {
            name: "pin".into(),
            schema: r#"{"properties":[]}"#.into(),
        }]
    }

    fn tools() -> Vec<Tool> {
        vec![Tool {
            name: "add".into(),
            description: "Add a pin.".into(),
            input_schema: r#"{"type":"object"}"#.into(),
            effect: None,
            idempotency: None,
        }]
    }

    fn call_tool(name: String, _arguments: String, _key: Option<String>) -> Result<String, String> {
        match name.as_str() {
            "add" => add("From a tool"),
            _ => Err(format!("no tool {name}")),
        }
    }
}

plugin_sdk::export!(Pins);
