//! A test plugin whose shape a test writes into the built component. Each
//! value below holds a marker and room for the text the test puts in its
//! place, so one build makes many plugins:
//!
//! - `@page@`: the title of its page `main`.
//! - `@command@`: the title of its palette command `go`.
//! - `@types@`: the object types it registers, with spaces between.
//! - `@field@`: the text in an editable field on its page, none without.
//! - `@dots@`: the paths of the dots in a graph that ends its page, with
//!   spaces between, no graph without.
//! - `@slow@`: with any text, each listing and each drawing takes a third of
//!   a second.
//!
//! A value nobody changed is `Shape`, `Go`, no types, no field, no
//! graph and quick.

use plugin_sdk::{
    Command, EditableStyle, Event, Node, ObjectType, Page, Plugin, View,
    graph::{Dot, Kind, Picture},
};

const ROOM: usize = 96;

const fn slot(text: &str) -> [u8; ROOM] {
    let mut slot = [b' '; ROOM];
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        slot[at] = bytes[at];
        at += 1;
    }
    slot
}

static PAGE: [u8; ROOM] = slot("@page@Shape");
static COMMAND: [u8; ROOM] = slot("@command@Go");
static TYPES: [u8; ROOM] = slot("@types@");
static FIELD: [u8; ROOM] = slot("@field@");
static DOTS: [u8; ROOM] = slot("@dots@");
static SLOW: [u8; ROOM] = slot("@slow@");

/// The text after the marker in `slot`, read as it is in the component.
fn text(slot: &'static [u8; ROOM], marker: &str) -> String {
    let bytes = std::hint::black_box(slot);
    String::from_utf8_lossy(&bytes[marker.len()..])
        .trim()
        .to_owned()
}

fn wait() {
    if text(&SLOW, "@slow@").is_empty() {
        return;
    }
    // A plugin has no clock, so it counts.
    for step in 0..30_000_000_u32 {
        std::hint::black_box(step);
    }
}

struct Shape;

impl Plugin for Shape {
    fn pages() -> Vec<Page> {
        wait();
        vec![Page {
            id: "main".into(),
            title: text(&PAGE, "@page@"),
        }]
    }

    fn render(_page: String) -> Vec<Node> {
        wait();
        let mut view = View::panel("root", None);
        view.text(View::ROOT, "line", "Shape is running.");
        let field = text(&FIELD, "@field@");
        if !field.is_empty() {
            view.editable(
                View::ROOT,
                "field",
                "Notes",
                &field,
                EditableStyle::Body,
                false,
            );
        }
        let dots: Vec<Dot> = text(&DOTS, "@dots@")
            .split_whitespace()
            .map(|path| Dot {
                id: path.to_owned(),
                label: "Plan".to_owned(),
                kind: 0,
                path: Some(path.to_owned()),
                faint: false,
            })
            .collect();
        if !dots.is_empty() {
            let kind = Kind {
                id: "file".into(),
                label: "Files".into(),
                color: None,
                shown: true,
            };
            let picture = Picture {
                kinds: vec![kind],
                dots,
                lines: Vec::new(),
            };
            view.graph("graph", "Dots", &picture)
                .expect("Noura takes the picture");
        }
        view.into_nodes()
    }

    fn handle_event(_page: String, _event: Event) {}

    fn commands() -> Vec<Command> {
        vec![Command {
            id: "go".into(),
            title: text(&COMMAND, "@command@"),
            palette: true,
            plugins: false,
        }]
    }

    fn run_command(_id: String, _input: String) -> Result<String, String> {
        Ok(String::new())
    }

    fn object_types() -> Vec<ObjectType> {
        text(&TYPES, "@types@")
            .split_whitespace()
            .map(|name| ObjectType {
                name: name.to_owned(),
                schema: r#"{"properties":[]}"#.into(),
            })
            .collect()
    }
}

plugin_sdk::export!(Shape);
