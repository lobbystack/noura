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
//! - `@slow@`: with any text, it has more pages, and each listing and each
//!   page takes about a thirtieth of a second. Drawing it all takes a
//!   while, and each call stays far enough from the 1 second limit for a
//!   busy computer.
//! - `@site@`: an address it asks before it lists its pages.
//! - `@panel@`: the properties panel of its objects: `text` draws a line,
//!   `bare` a root without children, `broken` a root whose child doesn't
//!   exist, `panic` panics, and `press` a line and a button whose
//!   press panics. Without any, it returns no nodes.
//!
//! A value nobody changed is `Shape`, `Go`, no types, no field, no
//! graph, no site and quick.

use plugin_sdk::{
    Command, EditableStyle, Event, Node, ObjectType, Page, Plugin, View,
    graph::{Dot, Kind, Picture},
    network,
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
static SITE: [u8; ROOM] = slot("@site@");
static PANEL: [u8; ROOM] = slot("@panel@");

/// The text after the marker in `slot`, read as it is in the component.
fn text(slot: &'static [u8; ROOM], marker: &str) -> String {
    let bytes = std::hint::black_box(slot);
    String::from_utf8_lossy(&bytes[marker.len()..])
        .trim()
        .to_owned()
}

fn slow() -> bool {
    !text(&SLOW, "@slow@").is_empty()
}

fn wait() {
    if !slow() {
        return;
    }
    // A plugin has no clock, so it counts.
    for step in 0..3_000_000_u32 {
        std::hint::black_box(step);
    }
}

fn ask() {
    let url = text(&SITE, "@site@");
    if !url.is_empty() {
        // The test cares that it asked, not what came back.
        let _ = network::fetch(&network::Request {
            method: network::Method::Get,
            url,
            headers: Vec::new(),
            body: Vec::new(),
        });
    }
}

struct Shape;

impl Plugin for Shape {
    fn pages() -> Vec<Page> {
        wait();
        ask();
        let title = text(&PAGE, "@page@");
        let mut pages = vec![Page {
            id: "main".into(),
            title: title.clone(),
        }];
        if slow() {
            pages.extend((2..=8).map(|page| Page {
                id: format!("page-{page}"),
                title: format!("{title} {page}"),
            }));
        }
        pages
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

    fn render_panel(_object: String) -> Vec<Node> {
        let mut view = View::panel("root", Some("Shape"));
        match text(&PANEL, "@panel@").as_str() {
            "text" => {
                view.text(View::ROOT, "line", "Shape has a panel.");
            }
            "bare" => {}
            "broken" => {
                let mut nodes = view.into_nodes();
                nodes[0].children = vec![5];
                return nodes;
            }
            "panic" => panic!("the shape plugin panics on purpose"),
            "press" => {
                view.text(View::ROOT, "line", "Shape has a panel.");
                view.button(View::ROOT, "fail", "Fail");
            }
            _ => return Vec::new(),
        }
        view.into_nodes()
    }

    fn handle_panel_event(_object: String, _event: Event) {
        panic!("the shape plugin panics on purpose");
    }
}

plugin_sdk::export!(Shape);
