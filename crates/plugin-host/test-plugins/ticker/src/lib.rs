//! A test plugin whose pages count how often they were drawn. Its Ticking
//! page asks to be drawn again a second later while it runs, and its
//! buttons ask for a notification a second from now, or take it back.

use std::sync::Mutex;

use plugin_sdk::notifications::{Notification, notify_after, withdraw};
use plugin_sdk::{Event, Node, Page, Plugin, View, clock};

struct Ticker;

struct State {
    ticking: u32,
    still: u32,
    /// How long the Ticking page asks for, or none when it stopped.
    every: Option<u32>,
    said: String,
}

static STATE: Mutex<State> = Mutex::new(State {
    ticking: 0,
    still: 0,
    every: None,
    said: String::new(),
});

fn ask(id: &str, seconds: u32) -> String {
    let notification = Notification {
        id: id.into(),
        title: format!("{id} is over"),
        body: String::new(),
        actions: Vec::new(),
    };
    match notify_after(&notification, seconds) {
        Ok(()) => format!("asked for {id}"),
        Err(error) => format!("{error:?}"),
    }
}

impl Plugin for Ticker {
    fn pages() -> Vec<Page> {
        [("ticking", "Ticking"), ("still", "Still")]
            .map(|(id, title)| Page {
                id: id.into(),
                title: title.into(),
            })
            .to_vec()
    }

    fn render(page: String) -> Vec<Node> {
        let mut state = STATE.lock().unwrap();
        let mut view = View::panel("root", Some(&page));
        if page == "ticking" {
            state.ticking += 1;
            if let Some(seconds) = state.every {
                // The last call counts.
                clock::redraw_after(3600);
                clock::redraw_after(seconds);
            }
            view.text(View::ROOT, "count", &format!("Drawn {}", state.ticking));
            view.text(View::ROOT, "said", &format!("Said: {}", state.said));
            for (id, label) in [
                ("start", "Start"),
                ("later", "Start later"),
                ("stop", "Stop"),
                ("focus", "Notify"),
                ("break", "Notify again"),
                ("withdraw", "Take back"),
                ("never", "Notify in a week"),
            ] {
                view.button(View::ROOT, id, label);
            }
        } else {
            state.still += 1;
            view.text(View::ROOT, "count", &format!("Drawn {}", state.still));
        }
        view.into_nodes()
    }

    fn handle_event(_page: String, event: Event) {
        let mut state = STATE.lock().unwrap();
        // Only a page being drawn asks to be drawn again.
        clock::redraw_after(1);
        let Event::Pressed(node) = event else {
            return;
        };
        match node.as_str() {
            "start" => state.every = Some(0),
            "later" => state.every = Some(3600),
            "stop" => state.every = None,
            "focus" => state.said = ask("focus", 1),
            "break" => state.said = ask("break", 1),
            "withdraw" => state.said = format!("{:?}", withdraw("focus")),
            "never" => state.said = ask("focus", 7 * 24 * 60 * 60),
            _ => {}
        }
    }
}

plugin_sdk::export!(Ticker);
