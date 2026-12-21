//! The Chat page's sidebar section: plain interactive chats with a menu to
//! rename each or pick how long Noura keeps it, plus New chat.

use plugin_sdk::{
    Event, Node, View,
    ai::{self, Chat, Retention},
};

use crate::{State, reason};

const NEW_CHAT: &str = "new-chat";
const NEW_CHAT_DRAFT: &str = "new-chat-draft";
pub(crate) const CHATS: &str = "chats";
const CHAT_NAME: &str = "chat-name";

const RENAME: &str = "rename:";
const KEEP: &str = "keep:";
const EPHEMERAL: &str = "ephemeral:";

pub(crate) fn sidebar(state: &State) -> Vec<Node> {
    let mut view = View::panel("chat-list", Some("Chats"));
    let chats: Vec<Chat> = ai::chats()
        .unwrap_or_default()
        .into_iter()
        .filter(|chat| chat.orb.is_none())
        .collect();
    let shown_chat = if state.new_chat {
        Some(NEW_CHAT_DRAFT)
    } else {
        state
            .chat
            .as_deref()
            .filter(|id| chats.iter().any(|chat| chat.id == *id))
            .or_else(|| chats.first().map(|chat| chat.id.as_str()))
    };

    let list = view.list(View::ROOT, CHATS, "Chats");
    view.open_on_click(list);
    if state.new_chat {
        view.item(list, NEW_CHAT_DRAFT, "New chat", None);
    }
    for chat in &chats {
        let item = view.item(list, &chat.id, &chat.title, None);
        if state
            .renaming
            .as_ref()
            .is_some_and(|(renaming, _)| renaming == &chat.id)
        {
            view.name_field(item, CHAT_NAME, "Chat name", &chat.title);
        } else {
            draw_chat_menu(&mut view, item, chat);
        }
    }
    if let Some(shown) = shown_chat {
        view.select(list, shown);
    }
    view.button(View::ROOT, NEW_CHAT, "New chat");

    if let Some(notice) = &state.sidebar_notice {
        view.text(View::ROOT, "chat-notice", notice);
    }
    view.into_nodes()
}

fn draw_chat_menu(view: &mut View, item: u32, chat: &Chat) {
    let menu = view.menu(item, &format!("menu:{}", chat.id), "Chat options");
    let item = |action: &str| format!("{action}{}:{}", chat.id, chat.revision);
    view.menu_item(menu, &item(RENAME), "Rename", true);
    view.separator(menu, &format!("separator:{}", chat.id));
    view.menu_item(
        menu,
        &item(KEEP),
        "Keep until I delete it",
        chat.retention != Retention::Permanent,
    );
    view.menu_item(
        menu,
        &item(EPHEMERAL),
        "Remove after 30 days",
        chat.retention != Retention::Ephemeral,
    );
}

pub(crate) fn handle(state: &mut State, event: &Event) -> bool {
    match event {
        Event::Pressed(node) if node == NEW_CHAT => {
            state.chat = None;
            state.new_chat = true;
            state.panel = false;
            state.notice = None;
            state.panel_notice = None;
            state.sidebar_notice = None;
            state.renaming = None;
            state.run = None;
        }
        Event::Selected(target) | Event::Activated(target) if target.node == CHATS => {
            if target.item == NEW_CHAT_DRAFT {
                state.chat = None;
                state.new_chat = true;
            } else {
                state.chat = Some(target.item.clone());
                state.new_chat = false;
            }
            state.notice = None;
            state.panel_notice = None;
            state.renaming = None;
            state.run = None;
        }
        Event::Chosen(node) => {
            let chosen = |action: &str| {
                node.strip_prefix(action)
                    .and_then(|rest| rest.split_once(':'))
                    .map(|(id, revision)| (id.to_owned(), revision.to_owned()))
            };
            if let Some(chat) = chosen(RENAME) {
                state.renaming = Some(chat);
            } else if let Some((chat, revision)) = chosen(KEEP) {
                keep(state, &chat, &revision, Retention::Permanent);
            } else if let Some((chat, revision)) = chosen(EPHEMERAL) {
                keep(state, &chat, &revision, Retention::Ephemeral);
            } else {
                return false;
            }
        }
        Event::Named(naming) if naming.node == CHAT_NAME => rename(state, &naming.name),
        Event::Cancelled(node) if node == CHAT_NAME => state.renaming = None,
        _ => return false,
    }
    true
}

fn rename(state: &mut State, title: &str) {
    let Some((chat, revision)) = state.renaming.take() else {
        return;
    };
    state.sidebar_notice = ai::rename_chat(&chat, title, &revision)
        .err()
        .map(|error| reason(&error));
}

fn keep(state: &mut State, chat: &str, revision: &str, retention: Retention) {
    state.sidebar_notice = ai::set_retention(chat, retention, revision)
        .err()
        .map(|error| reason(&error));
}
