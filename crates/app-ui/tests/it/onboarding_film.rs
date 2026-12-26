//! Films the first run in the real window, from the welcome to the first
//! words in the new workspace, with the plugins the packages ship. Build
//! those with `scripts/build-shipped-plugins.sh` first.
//!
//! ```text
//! NOURA_RENDERS=/tmp/films cargo test -p app-ui --test it onboarding_film:: -- --ignored
//! ffmpeg -framerate 60 -i /tmp/films/flow-en-light/%04d.jpg -pix_fmt yuv420p flow.mp4
//! ```
//!
//! `NOURA_FLOW` films one language, `en` or `fr`.
//! `NOURA_STEP` keeps one frame in so many, for a quick look. A frame
//! takes longer to draw than it lasts, so work on the disk looks faster
//! here than it is.

use std::path::{Path, PathBuf};

use crate::renders::{theme_name, write_png};
use crate::support::{
    FakeSystem,
    scenes::{self, Draw, Ui},
    settle,
};
use app_core::{App, LanguageChoice, Platform, PluginDownloads, web_client::OfflineWebClient};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Theme, accesskit::Role, pos2, vec2};
use egui_kittest::kittest::Queryable;

/// What the person presses and types, in one language.
#[derive(Clone, Copy)]
pub(crate) struct Words {
    pub code: &'static str,
    language: LanguageChoice,
    pub start: &'static str,
    name: &'static str,
    pub next: &'static str,
    abouts: [&'static str; 2],
    switch: &'static str,
    pub create: &'static str,
    note: &'static str,
}

pub(crate) const ENGLISH: Words = Words {
    code: "en",
    language: LanguageChoice::En,
    start: "New workspace",
    name: "Home",
    next: "Continue",
    abouts: ["About Projects", "About Calendar"],
    switch: "Orbs",
    create: "Create workspace",
    note: "Buy tomato seeds on Saturday",
};

pub(crate) const FRENCH: Words = Words {
    code: "fr",
    language: LanguageChoice::Fr,
    start: "Nouvel espace",
    name: "Maison",
    next: "Continuer",
    abouts: ["À propos : Projets", "À propos : Calendrier"],
    switch: "Orbs",
    create: "Créer l’espace de travail",
    note: "Acheter des graines de tomates samedi",
};

#[test]
#[ignore = "draws a movie's frames to JPEG files, which needs a GPU"]
fn the_first_run_films() {
    std::thread::scope(|scope| {
        let wanted = std::env::var("NOURA_FLOW").ok();
        let wanted = |words: &Words| wanted.as_deref().is_none_or(|code| code == words.code);
        for words in [ENGLISH, FRENCH].into_iter().filter(wanted) {
            for theme in [Theme::Light, Theme::Dark] {
                scope.spawn(move || film(words, theme));
            }
        }
    });
}

/// The dialog over an open workspace, as the switcher opens it.
#[test]
#[ignore = "draws the dialog to PNG files, which needs a GPU"]
fn the_dialog_renders_over_a_workspace() {
    for theme in [Theme::Light, Theme::Dark] {
        let how = Draw::Window { theme, gpu: true };
        let mut harness = scenes::draw("website-note", how).unwrap().harness;
        harness.get_by_label_contains("Workspace: ").click();
        settle(&mut harness);
        harness
            .get_by_role_and_label(Role::MenuItem, "New workspace…")
            .click();
        settle(&mut harness);
        let image = harness.render().unwrap();
        write_png(&image, &format!("over-workspace-{}", theme_name(theme)));
    }
}

/// The first screen of a new workspace, with the plugins that start on and
/// with every plugin off.
#[test]
#[ignore = "draws the window to PNG files, which needs a GPU"]
fn the_first_screen_renders() {
    for theme in [Theme::Light, Theme::Dark] {
        for (off, name) in [(&[][..], "defaults"), (&["Tasks", "Calendar"][..], "none")] {
            let (mut harness, _) = first_run(ENGLISH, theme);
            settle(&mut harness);
            for button in [ENGLISH.start, ENGLISH.next] {
                harness.get_by_role_and_label(Role::Button, button).click();
                settle(&mut harness);
            }
            for plugin in off {
                harness.get_by_role_and_label(Role::Switch, plugin).click();
                settle(&mut harness);
            }
            harness
                .get_by_role_and_label(Role::Button, ENGLISH.create)
                .click();
            settle(&mut harness);
            settle(&mut harness);
            assert!(harness.state().app().workspace().is_some());
            let image = harness.render().unwrap();
            write_png(
                &image,
                &format!("first-screen-{name}-{}", theme_name(theme)),
            );
        }
    }
}

/// Noura before its first workspace, and the Documents folder.
pub(crate) fn first_run(words: Words, theme: Theme) -> (Ui, PathBuf) {
    let home = tempfile::tempdir().unwrap();
    let documents = home.path().join("Documents");
    std::fs::create_dir(&documents).unwrap();
    let app_data = tempfile::tempdir().unwrap();
    let system = FakeSystem::new(Platform::MacOs);
    *system.documents.lock().unwrap() = Some(documents.clone());
    *system.home.lock().unwrap() = Some(home.path().to_owned());
    let mut app = App::launch_with(app_data.path(), system);
    app.set_web_client(std::sync::Arc::new(OfflineWebClient));
    app.set_ai_suggestions_auto(false);
    app.set_language(words.language);
    let packaging = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/packaging");
    app.set_shipped_plugins(packaging.join("plugins"));
    app.set_plugin_downloads(
        PluginDownloads::in_folder(app_core::VERSION, &packaging.join("plugin-downloads")).unwrap(),
    );
    let harness = scenes::window(
        app,
        Platform::MacOs,
        theme,
        true,
        1.0 / 60.0,
        (app_data, home),
    );
    (harness, documents)
}

fn film(words: Words, theme: Theme) {
    let (mut harness, documents) = first_run(words, theme);
    harness.set_render_cursor(true);
    let folder = PathBuf::from(std::env::var_os("NOURA_RENDERS").unwrap_or("/tmp/films".into()))
        .join(format!("flow-{}-{}", words.code, theme_name(theme)));
    std::fs::create_dir_all(&folder).unwrap();
    let mut film = Film {
        harness,
        folder,
        every: std::env::var("NOURA_STEP").map_or(1, |step| step.parse().unwrap()),
        frames: 0,
        hand: pos2(900.0, 700.0),
    };

    film.roll(1.4);
    film.press(Role::Button, words.start);
    film.roll(0.9);
    film.types(words.name);
    film.roll(0.5);
    film.press(Role::Button, words.next);
    film.roll(0.7);
    for about in words.abouts {
        film.goes(Role::Button, about);
        film.roll(5.5);
    }
    film.press(Role::Switch, words.switch);
    film.roll(0.6);
    assert_eq!(std::fs::read_dir(&documents).unwrap().count(), 0);
    film.press(Role::Button, words.create);
    while film.harness.state().app().workspace().is_none() {
        film.roll(0.1);
    }
    film.roll(1.2);
    film.types(words.note);
    film.roll(1.6);
    assert!(documents.join(words.name).join(".noura").is_dir());
}

struct Film {
    harness: Ui,
    folder: PathBuf,
    every: usize,
    frames: usize,
    hand: Pos2,
}

impl Film {
    fn frame(&mut self) {
        self.harness.step();
        if self.frames.is_multiple_of(self.every) {
            let image = self.harness.render().unwrap();
            let image = image::DynamicImage::ImageRgba8(image).to_rgb8();
            let name = format!("{:04}.jpg", self.frames / self.every);
            image.save(self.folder.join(name)).unwrap();
        }
        self.frames += 1;
    }

    fn roll(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            self.frame();
        }
    }

    /// Take the pointer to a control, as a hand does.
    fn goes(&mut self, role: Role, label: &str) {
        let to = self.harness.get_by_role_and_label(role, label).rect();
        let to = to.center() + vec2(2.0, 1.0);
        let from = self.hand;
        let steps = (24.0 + from.distance(to) / 16.0) as usize;
        for step in 1..=steps {
            let along = step as f32 / steps as f32;
            let eased = along * along * (3.0 - 2.0 * along);
            self.hand = from.lerp(to, eased);
            self.harness.event(Event::PointerMoved(self.hand));
            self.frame();
        }
        self.roll(0.15);
    }

    fn press(&mut self, role: Role, label: &str) {
        self.goes(role, label);
        for pressed in [true, false] {
            self.harness.event(Event::PointerButton {
                pos: self.hand,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
            self.roll(0.08);
        }
    }

    fn types(&mut self, text: &str) {
        for letter in text.chars() {
            if letter == '\n' {
                self.harness.key_press(Key::Enter);
            } else {
                self.harness.event(Event::Text(letter.to_string()));
            }
            self.roll(0.07);
        }
    }
}
