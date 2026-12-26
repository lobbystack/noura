//! The screens Noura's pictures show. Each look opens every screen, so the
//! steps go by a control's place where its name changes with the language.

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

/// A screen's name, and the step that opens it from the one before.
type Screen = (&'static str, fn(&Noura) -> Result);

const FIRST_LAUNCH: &[Screen] = &[
    ("welcome", |_| Ok(())),
    ("new-workspace", |noura| noura.click_nth("dialog button", 1)),
    ("choose-plugins", |noura| {
        noura.click_nth("dialog button", 3)
    }),
    ("first-note", |noura| {
        noura.press(xa11y::Key::Enter)?;
        noura.see("text_area").map(|_| ())
    }),
];

const EMPTY: &[Screen] = &[("orbs-empty", |noura| noura.click_nth("landmark link", 3))];

const PLUGIN_FILES: &[Screen] = &[
    ("event-note", |noura| {
        journeys::open_file(noura, "Events", "Seed swap")
    }),
    ("task-note", |noura| {
        journeys::open_file(noura, "Tasks", "Plant the beans")
    }),
    ("orb-file", |noura| {
        journeys::open_file(noura, "Orbs", "Garden helper")
    }),
    ("first-orb", |noura| noura.click_nth("landmark link", 3)),
];

/// Draw every screen in `look`. Returns what went wrong.
pub fn draw(noura: &mut Noura, pictures: &Pictures, look: &Look) -> Vec<String> {
    let mut problems = Vec::new();
    let sets = [
        (FIRST_LAUNCH, None),
        (EMPTY, Some(&[][..])),
        (PLUGIN_FILES, Some(FILES)),
    ];
    for (screens, files) in sets {
        if let Err(problem) = open(noura, look, files) {
            problems.push(problem);
            continue;
        }
        for (name, step) in screens {
            let name = format!("{name}-{}", look.name);
            let drawn = step(noura)
                .and_then(|()| noura.settle())
                .and_then(|()| pictures.check(noura, &name));
            if let Err(problem) = drawn {
                // The steps after one that didn't work start from nowhere.
                let lost = !problem.starts_with(&name);
                problems.push(if lost {
                    format!("{name}: {problem}")
                } else {
                    problem
                });
                if lost {
                    break;
                }
            }
        }
        if let Err(problem) = noura.quit() {
            problems.push(problem);
        }
    }
    problems
}

/// Open Noura as `look` says: a first launch, or a workspace with `files`.
fn open(noura: &mut Noura, look: &Look, files: Option<&[(&str, &str)]>) -> Result {
    noura.home.empty().map_err(|error| error.to_string())?;
    if let Some(files) = files {
        noura
            .home
            .workspace(&PLUGINS, files)
            .map_err(|error| error.to_string())?;
    }
    noura
        .home
        .choose(look.appearance, look.language)
        .map_err(|error| error.to_string())?;
    noura.open()?;
    noura.resize(look.size)?;
    noura.settle()
}
