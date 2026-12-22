//! The Chat side panel: the chat's title and Ask before changes. The model
//! and its effort live in the composer; no Orbs routines, activity, grants,
//! or suggestions live here.

use plugin_sdk::View;

use crate::look;

const PANEL: &str = "chat-panel";
const TITLE: &str = "chat-title";
const WIDTH: u32 = 320;

pub(crate) fn draw(view: &mut View, chat_title: &str) {
    let panel = view.side_panel(PANEL, chat_title, WIDTH);
    view.section_heading(panel, TITLE, chat_title, None);
    view.orb_capabilities(panel, "orb-capabilities", look::DEFAULT_ORB);
}
