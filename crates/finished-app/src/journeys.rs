//! What people do with Noura, from start to end.

use std::time::Duration;

use xa11y::Key;

use crate::{
    home::PLUGINS,
    model,
    noura::{Noura, Result, until},
};

pub type Journey = fn(&mut Noura) -> Result;

pub const ALL: [(&str, Journey); 9] = [
    ("first-note", first_note),
    ("first-orb", first_orb),
    ("providers", providers),
    ("plugin-files", plugin_files),
    ("search-and-links", search_and_links),
    ("tasks", tasks),
    ("events", events),
    ("chat", chat),
    ("orb-run", orb_run),
];

/// How each platform's accessibility layer reports AccessKit's `Switch`.
#[cfg(target_os = "windows")]
const SWITCH: &str = "check_box";
#[cfg(not(target_os = "windows"))]
const SWITCH: &str = "switch";

/// How each platform's accessibility layer reports AccessKit's
/// `MultilineTextInput`.
#[cfg(target_os = "windows")]
const TEXT_AREA: &str = "text_field";
#[cfg(not(target_os = "windows"))]
const TEXT_AREA: &str = "text_area";

/// How each platform's accessibility layer reports AccessKit's
/// `ListBoxOption`.
#[cfg(target_os = "macos")]
const LIST_OPTION: &str = "static_text";
#[cfg(not(target_os = "macos"))]
const LIST_OPTION: &str = "list_item";

/// How each platform's accessibility layer reports AccessKit's
/// `MenuItemRadio`.
#[cfg(target_os = "linux")]
const RADIO_MENU_ITEM: &str = "radio_menu_item";
#[cfg(not(target_os = "linux"))]
const RADIO_MENU_ITEM: &str = "menu_item";

/// From the first launch to a note that's still there after a restart, with
/// every page the chosen plugins add opened once on the way.
fn first_note(noura: &mut Noura) -> Result {
    noura.home.empty().map_err(|error| error.to_string())?;
    noura.open()?;
    noura.click("button[name='New workspace']")?;
    noura.see("text_field[name='Name'][value='My workspace']")?;
    noura.click("button[name='Continue']")?;
    for plugin in [
        "Projects",
        "Graph",
        "Dictation",
        "Transcription",
        "Chat",
        "Orbs",
    ] {
        noura.click(&format!("{SWITCH}[name='{plugin}']"))?;
    }
    noura.click("button[name='Create workspace']")?;

    noura.click(&format!("{TEXT_AREA}[name='Note text']"))?;
    noura.type_text("Buy seeds and string")?;
    let file = noura.home.documents().join("My workspace/Untitled.md");
    until("the note's file to hold the words", || {
        let text = std::fs::read_to_string(&file).ok()?;
        text.contains("Buy seeds and string").then_some(())
    })?;
    for page in ["Chat", "Orbs", "Tasks", "Calendar", "Projects", "Graph"] {
        noura.click(&format!("link[name='{page}']"))?;
        noura
            .settle()
            .map_err(|problem| format!("{page}: {problem}"))?;
    }

    noura.restart()?;
    noura.click("link[name='Files']")?;
    noura.click("tree_item[name='Untitled']")?;
    noura.see(&format!(
        "{TEXT_AREA}[name='Note text'][value*='Buy seeds and string']"
    ))?;
    noura.settle()
}

/// The empty Orbs page asks for one thing, and the first Orb opens once it has
/// a name.
fn first_orb(noura: &mut Noura) -> Result {
    workspace(noura, &PLUGINS, &[])?;
    noura.click("link[name='Orbs']")?;
    noura.see("static_text[name='Create your first Orb']")?;
    noura.settle()?;
    let buttons = noura.names("landmark[name='Document'] button")?;
    expect("The empty Orbs page", &buttons, &["New Orb"])?;

    noura.click("landmark[name='Document'] button[name='New Orb']")?;
    noura.see("text_field[name='Orb name']")?;
    noura.type_text("Garden helper")?;
    noura.press(Key::Enter)?;
    noura.see("text_field[name='Name'][value='Garden helper']")?;
    let file = noura
        .home
        .workspace_folder()
        .join("Orbs/Garden helper/Garden helper.md");
    until("the Orb's file", || file.exists().then_some(()))?;
    noura.settle()
}

/// Without a provider, Chat and an Orb each lead to their own page in
/// Settings, not to each other's.
fn providers(noura: &mut Noura) -> Result {
    workspace(noura, &PLUGINS, FILES)?;
    for (page, about) in [
        ("Chat", "Answers to questions about your notes"),
        ("Orbs", "AI helpers that work on a schedule"),
    ] {
        noura.click(&format!("link[name='{page}']"))?;
        noura.click("button[name='Other providers']")?;
        noura.see(&format!(
            "dialog[name='Settings'] static_text[name='{about}']"
        ))?;
        noura.settle()?;
        noura.click("dialog[name='Settings'] button[name='Close']")?;
    }
    Ok(())
}

/// A plugin's file opens as a note with nothing beside it, whether the plugin
/// is on or off.
fn plugin_files(noura: &mut Noura) -> Result {
    #[cfg(target_os = "macos")]
    const NOTE: [&str; 3] = [
        "text_field File name",
        "toolbar Formatting",
        "group Note text",
    ];
    #[cfg(not(target_os = "macos"))]
    const NOTE: [&str; 3] = [
        "text_field File name",
        "toolbar Formatting",
        "web_area Note text",
    ];
    // The one button each plugin puts beside the name of its file.
    const KINDS: [(&str, &str, &[&str]); 4] = [
        ("Events", "Seed swap", &["button Open event"]),
        ("Tasks", "Plant the beans", &["button Open task"]),
        ("Projects", "Greenhouse", &["button Open project"]),
        ("Orbs", "Garden helper", &[]),
    ];
    for plugins in [&PLUGINS[..], &[]] {
        workspace(noura, plugins, FILES)?;
        noura.click("link[name='Files']")?;
        for (folder, name, button) in KINDS {
            open_file(noura, folder, name)?;
            let expected = match plugins {
                [] => NOTE.to_vec(),
                _ => [button, &NOTE].concat(),
            };
            let what = format!("{name} with {} plugins", plugins.len());
            expect(&what, &noura.inside("landmark", "Document")?, &expected)?;
            noura.see("button[name='Show side panel']")?;
        }
        noura.quit()?;
    }
    Ok(())
}

/// Search finds a note by a word in it, and a link made from the keyboard
/// stays whole while the typing goes on.
fn search_and_links(noura: &mut Noura) -> Result {
    workspace(noura, &PLUGINS, FILES)?;
    noura.click("link[name='Files']")?;
    noura.click("tree_item[name='Welcome']")?;
    noura.click(&format!("{TEXT_AREA}[name='Note text']"))?;
    noura.shortcut('k')?;
    noura.see("dialog[name='Search'] text_field[name='Search']")?;
    noura.type_text("tomato")?;
    noura.click(&format!(
        "dialog[name='Search'] {LIST_OPTION}[name='Seed swap']"
    ))?;
    noura.see("text_field[name='File name'][value='Seed swap']")?;

    noura.click(&format!("{TEXT_AREA}[name='Note text']"))?;
    noura.type_text(" See the catalog")?;
    noura.see(&format!(
        "{TEXT_AREA}[name='Note text'][value*='See the catalog']"
    ))?;
    noura.select_word()?;
    // Let the rendered frame update the menu bar so Mod+K goes to the note.
    noura.settle()?;
    noura.shortcut('k')?;
    noura.see(&format!(
        "{TEXT_AREA}[name='Note text'][value*='[catalog]()']"
    ))?;
    noura.type_text("https://example.com/seeds")?;
    noura.see(&format!(
        "{TEXT_AREA}[name='Note text'][value*='[catalog](https://example.com/seeds)']"
    ))?;
    noura.press(Key::Enter)?;
    noura.type_text(" first.")?;
    noura.file_holds(
        "Events/Seed swap.md",
        "See the [catalog](https://example.com/seeds) first.",
    )?;
    noura.settle()
}

/// A task is created, checked off, and back after Undo.
fn tasks(noura: &mut Noura) -> Result {
    const FILE: &str = "Tasks/Water the beans.md";
    workspace(noura, &PLUGINS, FILES)?;
    noura.click("link[name='Tasks']")?;
    noura.click("button[name='New task']")?;
    noura.see("text_field[name='New task name']")?;
    noura.type_text("Water the beans")?;
    noura.press(Key::Enter)?;
    noura.file_holds(FILE, "status: todo")?;
    noura.click("check_box[name='Water the beans']")?;
    noura.file_holds(FILE, "status: done")?;
    noura.click("button[name='Undo']")?;
    noura.file_holds(FILE, "status: todo")?;
    noura.see("check_box[name='Water the beans']")?;
    noura.settle()
}

/// Escape on a new event leaves nothing, and a named one stays.
fn events(noura: &mut Noura) -> Result {
    workspace(noura, &PLUGINS, FILES)?;
    let count = |noura: &Noura| {
        let folder = noura.home.workspace_folder().join("Events");
        std::fs::read_dir(folder).map_or(0, Iterator::count)
    };
    let before = count(noura);
    noura.click("link[name='Calendar']")?;
    noura.click("button[name='New event']")?;
    noura.see("text_field[value='New event']")?;
    // The first Escape may only leave the title.
    noura.press(Key::Escape)?;
    noura.settle()?;
    if !noura.names("dialog[name='New event']")?.is_empty() {
        noura.press(Key::Escape)?;
    }
    until("the new event to go", || {
        let shown = noura.names("table[name='Calendar'] button").ok()?;
        let gone = !shown.iter().any(|name| name.contains("New event"));
        (gone && count(noura) == before).then_some(())
    })?;

    noura.click("button[name='New event']")?;
    noura.see("text_field[value='New event']")?;
    noura.type_text("Repot the fig")?;
    noura.press(Key::Enter)?;
    noura.file_holds("Events/Repot the fig.md", "type: event")?;
    noura.see("table[name='Calendar'] button[name*='Repot the fig']")?;
    noura.settle()
}

/// Chat answers once a model is connected, the chat is there after a restart,
/// and a note is added only once you allow it.
fn chat(noura: &mut Noura) -> Result {
    const REQUEST: &str = "Add a note about compost";
    workspace(noura, &PLUGINS, FILES)?;
    connect(noura, "Chat")?;
    say(noura, "Ask anything", "How many rows of beans?")?;
    noura.see("static_text[name='Two rows by the wall.']")?;

    noura.restart()?;
    noura.click("link[name='Chat']")?;
    noura.click(&format!(
        "list[name='Chats'] {LIST_OPTION}[name='How many rows of beans?']"
    ))?;
    noura.see("static_text[name='Two rows by the wall.']")?;

    noura.click("combo_box[name='Access']")?;
    noura.click(&format!("{RADIO_MENU_ITEM}[name='Ask first']"))?;
    let note = noura.home.workspace_folder().join("Compost.md");
    for (time, answer) in [(1, "Deny"), (2, "Allow")] {
        say(noura, "Ask anything", REQUEST)?;
        noura.see("dialog[name='Change Compost.md']")?;
        if note.exists() {
            return Err("Chat wrote the note before anyone allowed it.".to_owned());
        }
        wait_for_press_settle(noura)?;
        noura.click(&format!(
            "dialog[name='Change Compost.md'] button[name='{answer}']"
        ))?;
        until("the answer to end", || {
            let said = noura.names("static_text[name='That is settled.']").ok()?;
            (said.len() == time).then_some(())
        })?;
        if note.exists() != (answer == "Allow") {
            return Err(format!("After {answer}, the note is wrong."));
        }
    }
    noura.file_holds("Compost.md", "Turn it every week.")?;
    noura.settle()
}

/// An Orb that asks before changes writes its note once you allow it, and a
/// routine it suggests is added once you allow that.
fn orb_run(noura: &mut Noura) -> Result {
    const ORB: &str = "Orbs/Garden helper/Garden helper.md";
    workspace(noura, &PLUGINS, FILES)?;
    connect(noura, "Orbs")?;
    noura.click("combo_box[name='Access']")?;
    noura.click(&format!("{RADIO_MENU_ITEM}[name='Ask first']"))?;
    noura.file_holds(ORB, "approval: ask")?;
    say(
        noura,
        "Message Garden helper",
        "Write down the watering plan",
    )?;
    noura.see("button[name='Allow']")?;
    let plan = noura.home.workspace_folder().join("Watering plan.md");
    if plan.exists() {
        return Err("The Orb wrote its note before anyone allowed it.".to_owned());
    }
    wait_for_press_settle(noura)?;
    noura.click("button[name='Allow']")?;
    noura.see("static_text[name='The watering plan is written down.']")?;
    noura.file_holds("Watering plan.md", "Water the beans at dusk.")?;

    say(noura, "Message Garden helper", "Look every morning")?;
    noura.see("*[name*='Every day at 8:00']")?;
    wait_for_press_settle(noura)?;
    noura.click("button[name='Allow']")?;
    noura.see("static_text[name='I look every morning from now on.']")?;
    noura.file_holds(ORB, "trigger: schedule 0 8 * * *")?;
    noura.settle()
}

/// Connect the stand-in model from `page`, as someone with a model on their
/// own computer does.
pub fn connect(noura: &Noura, page: &str) -> Result {
    let address = model::start()?;
    noura.click(&format!("link[name='{page}']"))?;
    noura.click("button[name='Other providers']")?;
    noura.click("button[name='Local or custom']")?;
    noura.click("text_field[name='Address']")?;
    noura.type_text(&address)?;
    noura.click("text_field[name='Model']")?;
    noura.type_text(model::NAME)?;
    noura.click("button[name='Save provider']")?;
    noura.click("dialog[name='Settings'] button[name='Close']")
}

/// Wait past `Presses::SETTLES` (500 ms) so the anti-accidental-click guard
/// on approval buttons accepts the click.
fn wait_for_press_settle(noura: &Noura) -> Result {
    noura.settle()?;
    std::thread::sleep(Duration::from_millis(250));
    Ok(())
}

/// Send `words` from the message box `to`.
fn say(noura: &Noura, to: &str, words: &str) -> Result {
    noura.click(&format!("{TEXT_AREA}[name='{to}']"))?;
    noura.type_text(words)?;
    noura.press(Key::Enter)
}

/// Open `name` from the sidebar, in `folder` or in a folder of its own there.
pub fn open_file(noura: &Noura, folder: &str, name: &str) -> Result {
    noura.click(&format!("tree_item[name='{folder}']"))?;
    noura.click(&format!("tree_item[name='{name}']"))?;
    if folder == "Projects" || folder == "Orbs" {
        noura.settle()?;
        noura.click_nth(&format!("tree_item[name='{name}']"), 2)?;
    }
    noura
        .see(&format!("text_field[value='{name}']"))
        .map(|_| ())
}

fn expect(what: &str, found: &[String], expected: &[&str]) -> Result {
    if found == expected {
        return Ok(());
    }
    Err(format!("{what} holds {found:?}, not {expected:?}."))
}

/// One file of each kind the plugins define, and a note. The dates are fixed,
/// so the pictures don't change with the day.
pub const FILES: &[(&str, &str)] = &[
    (
        "Welcome.md",
        "# Welcome\n\nBuy seeds, then [[Plant the beans]].\n",
    ),
    (
        "Tasks/Plant the beans.md",
        "---\nid: task_01m5457s50rw0rw95rfmt7dpy2\ntype: task\nstatus: in-progress\n\
         priority: medium\ndue: 2026-04-07\ncreated: 2026-03-17T05:27:00Z\n\
         updated: 2026-03-17T05:27:00Z\n---\nTwo rows by the wall.\n",
    ),
    (
        "Calendars/Family.md",
        "---\nid: calendar_01m92c4s00vt4ey4sy8bef49pv\ntype: calendar\ncolor: orange\n\
         created: 2026-03-05T05:52:00Z\nupdated: 2026-03-05T05:52:00Z\n---\n",
    ),
    (
        "Events/Seed swap.md",
        "---\nid: event_01m2z80rm0cpptxjfwdhveg6nt\ntype: event\n\
         calendar: calendar_01m92c4s00vt4ey4sy8bef49pv\nstart: 2026-04-11T10:30:00-05:00\n\
         end: 2026-04-11T11:30:00-05:00\ncreated: 2026-03-20T11:08:00Z\n\
         updated: 2026-03-20T11:08:00Z\n---\nBring the spare tomato seeds.\n",
    ),
    (
        "Projects/Greenhouse/Greenhouse.md",
        "---\nid: project_01m5y5nz10p2vccgczfqw7ckn4\ntype: project\nstatus: active\n\
         created: 2026-03-02T07:55:00Z\nupdated: 2026-03-02T07:55:00Z\n---\n\
         Glass first, shelves later.\n",
    ),
    (
        "Orbs/Garden helper/Garden helper.md",
        "---\nid: orb_01marw5rcqmjy05p6ywfqb66rm\ntype: orb\navatar: null\ncolor: null\n\
         provider: null\nmodel: null\neffort: null\ntools:\n- '*'\nreads: []\nwrites:\n- '*'\n\
         memory: null\ntriggers: []\nnetwork: []\nconnectors: []\nenv: []\ncode: true\n\
         browser: false\nfull_access: false\napproval: auto\npaused: false\n\
         created: 2026-03-04T09:51:08Z\nupdated: 2026-03-04T09:51:08Z\n---\n\
         Tell me which plants need water.\n",
    ),
];

/// Open Noura on a workspace with `plugins` on and `files` in it.
pub fn workspace(noura: &mut Noura, plugins: &[&str], files: &[(&str, &str)]) -> Result {
    noura
        .home
        .workspace(plugins, files)
        .map_err(|error| error.to_string())?;
    noura.open()
}
