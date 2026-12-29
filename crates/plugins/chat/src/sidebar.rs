//! The Chat page's sidebar section: plain interactive chats with a menu to
//! rename each or pick how long Noura keeps it, plus New chat.

use plugin_sdk::{
    Event, Node, View,
    ai::{self, Chat, Retention},
    buttons::Icon as ButtonIcon,
    locale,
};

use crate::{State, reason};

const NEW_CHAT: &str = "new-chat";
const NEW_CHAT_DRAFT: &str = "new-chat-draft";
pub(crate) const CHATS: &str = "chats";
const CHAT_NAME: &str = "chat-name:";

const RENAME: &str = "rename:";
const KEEP: &str = "keep:";
const EPHEMERAL: &str = "ephemeral:";

pub(crate) fn sidebar(state: &State) -> Vec<Node> {
    let lang = locale::lang();
    let chats_label = "Chats";
    let new_chat_label = lang.pick("New chat", "Nouveau chat", "Nuevo chat");
    let mut view = View::panel("chat-list", Some(chats_label));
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

    let list = view.list(View::ROOT, CHATS, chats_label);
    view.open_on_click(list);
    if state.new_chat {
        view.item(list, NEW_CHAT_DRAFT, new_chat_label, None);
    }
    for chat in &chats {
        let item = view.item(list, &chat.id, &chat.title, None);
        if state.renaming.as_ref() == Some(&chat.id) {
            view.name_field(
                item,
                &format!("{CHAT_NAME}{}", chat.id),
                lang.pick("Chat name", "Nom du chat", "Nombre del chat"),
                &chat.title,
            );
        } else {
            draw_chat_menu(&mut view, item, chat);
        }
    }
    if let Some(shown) = shown_chat {
        view.select(list, shown);
    }
    view.icon_button(View::ROOT, NEW_CHAT, new_chat_label, ButtonIcon::Create);

    if let Some(notice) = &state.sidebar_notice {
        view.text(View::ROOT, "chat-notice", notice);
    }
    view.into_nodes()
}

fn draw_chat_menu(view: &mut View, item: u32, chat: &Chat) {
    let lang = locale::lang();
    let menu = view.menu(
        item,
        &format!("menu:{}", chat.id),
        lang.pick("Chat options", "Options du chat", "Opciones del chat"),
    );
    let item = |action: &str| format!("{action}{}:{}", chat.id, chat.revision);
    view.menu_item(
        menu,
        &item(RENAME),
        lang.pick("Rename", "Renommer", "Renombrar"),
        true,
    );
    view.separator(menu, &format!("separator:{}", chat.id));
    view.menu_item(
        menu,
        &item(KEEP),
        lang.pick(
            "Keep until I delete it",
            "Conserver jusqu'à suppression",
            "Conservar hasta que lo elimine",
        ),
        chat.retention != Retention::Permanent,
    );
    view.menu_item(
        menu,
        &item(EPHEMERAL),
        lang.pick(
            "Remove after 30 days",
            "Supprimer après 30 jours",
            "Eliminar después de 30 días",
        ),
        chat.retention != Retention::Ephemeral,
    );
}

pub(crate) fn handle(state: &mut State, event: &Event) -> bool {
    match event {
        Event::Pressed(node) if node == NEW_CHAT => {
            state.chat = None;
            state.new_chat = true;
            state.notice = None;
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
            state.renaming = None;
            state.run = None;
        }
        Event::Chosen(node) => {
            let chosen = |action: &str| {
                node.strip_prefix(action)
                    .and_then(|rest| rest.split_once(':'))
                    .map(|(id, revision)| (id.to_owned(), revision.to_owned()))
            };
            if let Some((chat, _)) = chosen(RENAME) {
                state.renaming = Some(chat);
            } else if let Some((chat, revision)) = chosen(KEEP) {
                keep(state, &chat, &revision, Retention::Permanent);
            } else if let Some((chat, revision)) = chosen(EPHEMERAL) {
                keep(state, &chat, &revision, Retention::Ephemeral);
            } else {
                return false;
            }
        }
        Event::Named(naming) if naming.node.starts_with(CHAT_NAME) => {
            rename(state, &naming.node[CHAT_NAME.len()..], &naming.name);
        }
        Event::Cancelled(node) if node.starts_with(CHAT_NAME) => state.renaming = None,
        _ => return false,
    }
    true
}

/// Give the chat `id` the name you typed in its row. Its file may have
/// changed since, as when it answered meanwhile.
fn rename(state: &mut State, id: &str, title: &str) {
    if state.renaming.as_deref() == Some(id) {
        state.renaming = None;
    }
    let chats = ai::chats().unwrap_or_default();
    let Some(chat) = chats.iter().find(|chat| chat.id == id) else {
        return;
    };
    state.sidebar_notice = ai::rename_chat(id, title, &chat.revision)
        .err()
        .map(|error| reason(&error));
}

fn keep(state: &mut State, chat: &str, revision: &str, retention: Retention) {
    state.sidebar_notice = ai::set_retention(chat, retention, revision)
        .err()
        .map(|error| reason(&error));
}
