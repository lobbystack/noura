//! The screens Noura's pictures show. Steps go by a control's place, because
//! its name changes with the language.

use crate::{
    home::PLUGINS,
    journeys::{self, FILES},
    noura::{Noura, Result},
    pictures::Pictures,
};

pub struct Look {
    pub name: &'static str,
    appearance: &'static str,
    language: &'static str,
    size: (u32, u32),
}

const WIDE: (u32, u32) = (1100, 720);

/// Light and dark in English, then French, whose words are the longest, and
/// the smallest window Noura allows.
pub const LOOKS: [Look; 4] = [
    Look {
        name: "light",
        appearance: "light",
        language: "en",
        size: WIDE,
    },
    Look {
        name: "dark",
        appearance: "dark",
        language: "en",
        size: WIDE,
    },
    Look {
        name: "french",
        appearance: "light",
        language: "fr",
        size: WIDE,
    },
    Look {
        name: "narrow",
        appearance: "light",
        language: "en",
        size: (640, 420),
    },
];

/// The second the pictures' clock starts at, the day the task in
/// [`FILES`] is due. Otherwise the calendar would change every day.
const CLOCK: u64 = 1_775_570_400;

/// How to open a screen from the one before.
enum Open {
    /// It's there already.
    Shown,
    /// The page with this place in the rail, from 1.
    Page(usize),
    /// A note in a folder of the sidebar.
    File(&'static str, &'static str),
    /// The page with this place in Settings.
    Settings(usize),
    /// The page of the plugin with this place in Settings.
    Plugin(usize),
    Do(fn(&Noura) -> Result),
}

/// The looks a screen can differ in, beyond what other screens show.
enum In {
    Every,
    /// Settings pages share their colors and cards, so only the words count.
    Languages,
    /// Other screens show all it's made of.
    Light,
}

impl In {
    fn shows(&self, look: &Look) -> bool {
        match self {
            Self::Every => true,
            Self::Languages => matches!(look.name, "light" | "french"),
            Self::Light => look.name == "light",
        }
    }
}

struct Set {
    /// The plugins and files of its workspace, or none for a first launch.
    workspace: Option<(&'static [&'static str], Files)>,
    screens: &'static [(&'static str, In, Open)],
}

type Files = &'static [(&'static str, &'static str)];

const SETS: [Set; 4] = [
    Set {
        workspace: None,
        screens: &[
            ("welcome", In::Every, Open::Shown),
            (
                "new-workspace",
                In::Every,
                Open::Do(|noura| noura.click_nth("dialog button", 1)),
            ),
            (
                "choose-plugins",
                In::Every,
                Open::Do(|noura| noura.click_nth("dialog button", 3)),
            ),
            (
                "first-note",
                In::Every,
                Open::Do(|noura| {
                    noura.press(xa11y::Key::Enter)?;
                    noura.see("text_area").map(|_| ())
                }),
            ),
        ],
    },
    Set {
        workspace: Some((&PLUGINS, &[])),
        screens: &[
            ("files-empty", In::Every, Open::Page(1)),
            ("chat-empty", In::Every, Open::Page(2)),
            ("orbs-empty", In::Every, Open::Page(3)),
            ("tasks-empty", In::Every, Open::Page(4)),
            ("calendar-empty", In::Every, Open::Page(5)),
            ("projects-empty", In::Every, Open::Page(6)),
            ("graph-empty", In::Every, Open::Page(7)),
        ],
    },
    Set {
        workspace: Some((&[], &[])),
        screens: &[("no-plugins", In::Light, Open::Shown)],
    },
    Set {
        workspace: Some((&PLUGINS, FILES)),
        screens: &[
            ("event-note", In::Every, Open::File("Events", "Seed swap")),
            (
                "task-note",
                In::Every,
                Open::File("Tasks", "Plant the beans"),
            ),
            ("orb-file", In::Every, Open::File("Orbs", "Garden helper")),
            ("first-orb", In::Every, Open::Page(3)),
            ("tasks", In::Every, Open::Page(4)),
            ("calendar", In::Every, Open::Page(5)),
            ("projects", In::Every, Open::Page(6)),
            (
                "search",
                In::Every,
                Open::Do(|noura| {
                    noura.shortcut('k')?;
                    noura.see("dialog text_field")?;
                    noura.type_text("beans")
                }),
            ),
            (
                "settings-general",
                In::Every,
                Open::Do(|noura| {
                    noura.press(xa11y::Key::Escape)?;
                    noura.shortcut(',')?;
                    noura.see("dialog landmark button").map(|_| ())
                }),
            ),
            ("settings-interface", In::Languages, Open::Settings(2)),
            ("settings-editor", In::Languages, Open::Settings(3)),
            ("settings-shortcuts", In::Languages, Open::Settings(4)),
            ("settings-account", In::Languages, Open::Settings(5)),
            ("settings-workspace", In::Languages, Open::Settings(6)),
            ("settings-plugins", In::Every, Open::Settings(7)),
            ("settings-tools", In::Languages, Open::Settings(8)),
            ("settings-sync", In::Languages, Open::Settings(9)),
            ("settings-about", In::Languages, Open::Settings(10)),
            ("settings-calendar", In::Languages, Open::Plugin(1)),
            ("settings-chat", In::Every, Open::Plugin(2)),
            ("settings-dictation", In::Languages, Open::Plugin(3)),
            ("settings-graph", In::Languages, Open::Plugin(4)),
            ("settings-orbs", In::Languages, Open::Plugin(5)),
            ("settings-projects", In::Languages, Open::Plugin(6)),
            ("settings-tasks", In::Languages, Open::Plugin(7)),
            ("settings-transcription", In::Languages, Open::Plugin(8)),
        ],
    },
];

impl Open {
    fn go(&self, noura: &Noura) -> Result {
        const SETTINGS: &str = "dialog landmark button";
        match self {
            Self::Shown => Ok(()),
            Self::Page(nth) => noura.click_nth("landmark link", *nth),
            Self::File(folder, name) => journeys::open_file(noura, folder, name),
            Self::Settings(nth) => noura.click_nth(SETTINGS, *nth),
            Self::Plugin(nth) => {
                noura.click_nth(SETTINGS, 7)?;
                noura.click_nth("dialog list button", *nth)
            }
            Self::Do(step) => step(noura),
        }
    }
}

/// Draw every screen in `look`. Returns what went wrong.
pub fn draw(noura: &mut Noura, pictures: &Pictures, look: &Look) -> Vec<String> {
    let mut problems = Vec::new();
    noura.clock = Some(CLOCK);
    for set in &SETS {
        if !set.screens.iter().any(|(_, looks, _)| looks.shows(look)) {
            continue;
        }
        if let Err(problem) = open(noura, look, set) {
            problems.push(problem);
            continue;
        }
        for (name, looks, step) in set.screens {
            if !looks.shows(look) {
                continue;
            }
            let opened = step.go(noura);
            // A Mac's General page says when Noura last looked for updates.
            // Linux's .deb leaves updates to the system.
            if opened.is_ok() && *name == "settings-general" && cfg!(target_os = "macos") {
                continue;
            }
            let name = format!("{name}-{}", look.name);
            if let Err(problem) = opened {
                // The steps after one that didn't work start from nowhere.
                problems.push(format!("{name}: {problem}"));
                break;
            }
            problems.extend(pictures.check(noura, &name).err());
            if let Err(problem) = noura.no_trouble() {
                problems.push(format!("{name}: {problem}"));
            }
        }
        problems.extend(noura.quit().err());
    }
    noura.clock = None;
    problems
}

/// Open Noura as `look` says, on what `set` begins with.
fn open(noura: &mut Noura, look: &Look, set: &Set) -> Result {
    let said = |error: std::io::Error| error.to_string();
    match set.workspace {
        Some((plugins, files)) => noura.home.workspace(plugins, files),
        None => noura.home.empty(),
    }
    .map_err(said)?;
    noura
        .home
        .choose(look.appearance, look.language)
        .map_err(said)?;
    noura.open()?;
    noura.resize(look.size)?;
    noura.settle()
}
