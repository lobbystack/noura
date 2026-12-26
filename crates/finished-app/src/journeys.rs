//! What people do with Noura, from start to end.

use xa11y::Key;

use crate::{
    home::PLUGINS,
    noura::{Noura, Result, until},
};

pub type Journey = fn(&mut Noura) -> Result;

pub const ALL: [(&str, Journey); 4] = [
    ("first-note", first_note),
    ("first-orb", first_orb),
    ("providers", providers),
    ("plugin-files", plugin_files),
];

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
        noura.click(&format!("switch[name='{plugin}']"))?;
    }
    noura.click("button[name='Create workspace']")?;

    noura.click("text_area[name='Note text']")?;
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
    noura.see("text_area[name='Note text'][value*='Buy seeds and string']")?;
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
    const NOTE: [&str; 2] = ["text_field File name", "group Note text"];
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
    noura.home.empty().map_err(|error| error.to_string())?;
    noura
        .home
        .workspace(plugins, files)
        .map_err(|error| error.to_string())?;
    noura.open()
}
