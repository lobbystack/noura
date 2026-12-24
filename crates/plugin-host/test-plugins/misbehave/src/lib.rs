//! A test plugin for the host's limits. Its page, `misbehave`, draws a
//! line of text and four buttons; `nothing` does nothing, and pressing `loop` loops forever,
//! `allocate` allocates until the memory cap stops it, and `panic`
//! panics. Its command `loop` and its Inbox section `slow` loop forever
//! too, and its Inbox section `broken` returns a view whose root lists a
//! child that doesn't exist. The page `fine` always draws. Its tools
//! `loop`, `allocate` and `panic` do as their names say, and `fine`
//! answers `still fine`.

use plugin_sdk::{Command, Event, InboxSection, Node, NodeKind, Page, Plugin, Tool, View};

/// The schema of every tool: no arguments.
const NO_ARGUMENTS: &str = r#"{"type":"object","additionalProperties":false}"#;

struct Misbehave;

impl Plugin for Misbehave {
    fn pages() -> Vec<Page> {
        vec![Page {
            id: "misbehave".into(),
            title: "Misbehave".into(),
        }]
    }

    fn render(page: String) -> Vec<Node> {
        match page.as_str() {
            "loop" => spin(),
            "allocate" => allocate(),
            "panic" => panic!("the misbehave plugin panics on purpose"),
            _ => {
                let mut view = View::panel("root", Some("Misbehave"));
                view.text(View::ROOT, "line", "Still fine.");
                view.button(View::ROOT, "loop", "Loop forever");
                view.button(View::ROOT, "allocate", "Allocate too much");
                view.button(View::ROOT, "panic", "Panic");
                view.button(View::ROOT, "nothing", "Do nothing");
                view.into_nodes()
            }
        }
    }

    fn handle_event(_page: String, event: Event) {
        let Event::Pressed(node) = event else {
            return;
        };
        match node.as_str() {
            "loop" => {
                spin();
            }
            "allocate" => {
                allocate();
            }
            "panic" => panic!("the misbehave plugin panics on purpose"),
            _ => {}
        }
    }

    fn commands() -> Vec<Command> {
        vec![Command {
            id: "loop".into(),
            title: "Loop forever".into(),
            palette: true,
            plugins: true,
        }]
    }

    fn run_command(_id: String, _input: String) -> Result<String, String> {
        spin()
    }

    fn inbox_sections() -> Vec<InboxSection> {
        vec![
            InboxSection {
                id: "slow".into(),
                title: "Looping section".into(),
            },
            InboxSection {
                id: "broken".into(),
                title: "Broken section".into(),
            },
        ]
    }

    fn render_inbox_section(section: String) -> Vec<Node> {
        if section == "broken" {
            return vec![Node {
                id: "root".into(),
                kind: NodeKind::Panel(None),
                children: vec![7],
            }];
        }
        spin()
    }

    fn tools() -> Vec<Tool> {
        [
            ("loop", "Loops forever."),
            ("allocate", "Allocates until the memory cap stops it."),
            ("panic", "Panics."),
            ("fine", "Answers at once."),
        ]
        .into_iter()
        .map(|(name, description)| Tool {
            name: name.into(),
            description: description.into(),
            input_schema: NO_ARGUMENTS.into(),
            effect: None,
            idempotency: None,
        })
        .collect()
    }

    fn call_tool(name: String, _arguments: String, _key: Option<String>) -> Result<String, String> {
        match name.as_str() {
            "loop" => spin(),
            "allocate" => allocate(),
            "panic" => panic!("the misbehave plugin panics on purpose"),
            _ => Ok("still fine".into()),
        }
    }
}

/// Never returns.
fn spin() -> ! {
    let mut count: u64 = 0;
    loop {
        count = std::hint::black_box(count.wrapping_add(1));
    }
}

/// Allocates a mebibyte at a time until the host's memory cap refuses more
/// and the allocation fails. The cap counts the memory as it grows, so the
/// plugin leaves the bytes unwritten: writing 256 MB can take longer than
/// the plugin's 1-second time limit on a busy machine, which then stops it
/// first.
fn allocate() -> ! {
    let mut held: Vec<Vec<u8>> = Vec::new();
    loop {
        held.push(Vec::with_capacity(1 << 20));
        std::hint::black_box(&held);
    }
}

plugin_sdk::export!(Misbehave);
