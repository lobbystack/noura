//! A walk through the window that no error may interrupt: one file of
//! every type and every page of a workspace with nothing in it, with
//! Noura's plugins on, off and not installed.

use app_core::{App, IMAGE_EXTENSIONS, OpenAs};
use egui::{Shape, accesskit::Role};
use egui_kittest::kittest::{NodeT, Queryable};

use crate::support::{
    files::note,
    images::{Ui, png_at, svg},
    plugins::{self, Shipped},
    scenes::{Draw, Scene, Stage},
    settle, wait_until,
};

const SHIPPED: [Shipped; 8] = [
    plugins::TASKS,
    plugins::CALENDAR,
    plugins::PROJECTS,
    plugins::CHAT,
    plugins::ORBS,
    plugins::DICTATION,
    plugins::TRANSCRIPTION,
    plugins::GRAPH,
];

/// Whether Noura's plugins are on, off, or not installed.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Plugins {
    On,
    Off,
    Missing,
}

const EVERY: [Plugins; 3] = [Plugins::On, Plugins::Off, Plugins::Missing];

/// A window on `stage`, or `None` when the plugins aren't built.
fn window(stage: Stage, plugins: Plugins) -> Option<Scene> {
    if plugins != Plugins::Missing {
        stage.install(&SHIPPED, plugins == Plugins::On)?;
    }
    let scene = stage.draw(Draw::Test);
    assert_eq!(errors(&scene.harness), [""; 0], "at launch, {plugins:?}");
    Some(scene)
}

/// Everything the window says went wrong: text in the color of errors,
/// alerts, the notice, and the problems of the files and the plugins,
/// which their page in Settings names.
fn errors(harness: &Ui) -> Vec<String> {
    let mut errors = Vec::new();
    let red = harness.ctx.global_style().visuals.error_fg_color;
    for clipped in &harness.output().shapes {
        red_text(&clipped.shape, red, &mut errors);
    }
    let alerts = harness.query_all_by_role(Role::Alert);
    errors.extend(alerts.map(|alert| {
        let alert = alert.accesskit_node();
        alert.label().or(alert.value()).unwrap_or_default()
    }));
    let app = harness.state().app();
    errors.extend(app.notice().map(|notice| format!("{notice:?}")));
    errors.extend(app.problems().iter().map(|problem| format!("{problem:?}")));
    errors.extend(app.plugins().into_iter().filter_map(|row| row.problem));
    errors
}

fn red_text(shape: &Shape, red: egui::Color32, found: &mut Vec<String>) {
    match shape {
        Shape::Vec(shapes) => {
            for shape in shapes {
                red_text(shape, red, found);
            }
        }
        Shape::Text(text) => {
            let is_red = text.override_text_color.map_or_else(
                || {
                    text.galley.job.sections.iter().any(|section| {
                        let color = section.format.color;
                        color == red
                            || color == egui::Color32::PLACEHOLDER && text.fallback_color == red
                    })
                },
                |color| color == red,
            );
            if is_red {
                found.push(text.galley.text().to_owned());
            }
        }
        _ => {}
    }
}

/// Draw until the plugins have answered and stay quiet.
fn rest(harness: &mut Ui) {
    let mut quiet = 0;
    wait_until(harness, |harness| {
        let pending = harness.state().app().is_plugin_work_pending();
        quiet = if pending { 0 } else { quiet + 1 };
        quiet > 4
    });
}

/// An object of the type `name`, whose own properties are `properties`.
fn object(name: &str, properties: &str) -> String {
    format!(
        "---\nid: {name}_01jbcdefghjkmnpqrstvwxyz0a\ntype: {name}\n{properties}\
         created: 2026-10-20T10:00:00Z\nupdated: 2026-10-20T10:00:00Z\n---\nSome words.\n"
    )
}

/// The bytes of a small image, in the format `extension` names.
fn picture(extension: &str) -> Vec<u8> {
    match extension {
        "svg" => svg(40, 30),
        "avif" => include_bytes!("../fixtures/pic.avif").to_vec(),
        _ => {
            let format = image::ImageFormat::from_extension(extension).unwrap();
            let png = image::load_from_memory(&png_at(40, 30, None)).unwrap();
            let mut bytes = std::io::Cursor::new(Vec::new());
            png.to_rgb8().write_to(&mut bytes, format).unwrap();
            bytes.into_inner()
        }
    }
}

/// One file of every type that opens in a tab, and its bytes.
fn files() -> Vec<(String, Vec<u8>)> {
    const CHAT: &str = "chat_id: chat_01jbcdefghjkmnpqrstvwxyz0a\n";
    let message = format!("{CHAT}kind: user\nstatus: completed\ncontent_type: text/markdown\n");
    let texts = [
        ("Note.md", note("a", "# Note\n\nSome words.\n")),
        ("Empty.md", String::new()),
        ("Without properties.md", "Some words.\n".to_owned()),
        (
            "Task.md",
            object("task", "status: todo\npriority: medium\n"),
        ),
        ("Event.md", object("event", "start: 2026-10-22\n")),
        ("Project.md", object("project", "status: active\n")),
        ("Orb.md", object("orb", "title: Gardener\n")),
        (
            "Chat.md",
            object(
                "chat",
                "title: Garden\nretention: permanent\nretention_days: null\n",
            ),
        ),
        ("Message.md", object("chat-message", &message)),
        (
            "Transcript.md",
            object("transcript", "transcription: '[[Transcription]]'\n"),
        ),
        (
            "Transcription.md",
            object("transcription", "attendees: []\n"),
        ),
        // A type of a plugin that this workspace has never had.
        ("Recipe.md", object("recipe", "course: dessert\n")),
        ("Text.txt", "Some words.\n".to_owned()),
        ("Table.csv", "plant,height\nfern,30\n".to_owned()),
        ("Data.json", "{\"plant\": \"fern\"}\n".to_owned()),
        ("Code.rs", "fn main() {}\n".to_owned()),
        ("Makefile", "all:\n\techo done\n".to_owned()),
    ];
    let texts = texts.map(|(name, text)| (name.to_owned(), text.into_bytes()));
    let pictures =
        IMAGE_EXTENSIONS.map(|extension| (format!("Picture.{extension}"), picture(extension)));
    let pdf = include_bytes!("../../../app-core/tests/fixtures/pdf/text.pdf").to_vec();
    texts
        .into_iter()
        .chain(pictures)
        .chain([("Paper.pdf".to_owned(), pdf)])
        .collect()
}

/// The file or page the active tab shows, once it has drawn.
fn shows(harness: &Ui, name: &str) -> bool {
    let app = harness.state().app();
    let open = app
        .document()
        .is_some_and(|file| file.relative_path == name);
    let drawn = if name.ends_with(".pdf") {
        app.active_tab()
            .and_then(|tab| app.pdf(tab.id()))
            .is_some_and(|pdf| pdf.page_count() > 0)
    } else if app_core::is_image(name) {
        harness.query_by_role_and_label(Role::Image, name).is_some()
    } else {
        harness
            .query_by_role_and_label(Role::Document, "Note text")
            .is_some()
    };
    open && drawn
}

#[test]
fn a_file_of_every_type_opens_without_an_error() {
    let files = files();
    for plugins in EVERY {
        let stage = Stage::workspace("Garden");
        for (name, bytes) in &files {
            std::fs::write(stage.folder().join(name), bytes).unwrap();
        }
        std::fs::write(stage.folder().join("Archive.zip"), b"PK").unwrap();
        let Some(mut scene) = window(stage, plugins) else {
            return;
        };
        let harness = &mut scene.harness;
        for (name, _) in &files {
            harness
                .state_mut()
                .app_mut()
                .open_file(name, OpenAs::Preview);
            let mut seen = Vec::new();
            wait_until(harness, |harness| {
                seen = errors(harness);
                shows(harness, name) || !seen.is_empty()
            });
            rest(harness);
            seen.extend(errors(harness));
            assert_eq!(seen, [""; 0], "{name}, plugins {plugins:?}");
        }
        // Any other file goes to the system's app.
        harness
            .state_mut()
            .app_mut()
            .open_file("Archive.zip", OpenAs::Preview);
        settle(harness);
        assert_eq!(errors(harness), [""; 0], "Archive.zip, plugins {plugins:?}");
        let calls = scene.system.calls();
        assert!(
            calls.iter().any(|call| call.ends_with("Archive.zip")),
            "{calls:?}"
        );
    }
}

#[test]
fn every_page_of_an_empty_workspace_opens_without_an_error() {
    for plugins in EVERY {
        let Some(mut scene) = window(Stage::workspace("Garden"), plugins) else {
            return;
        };
        let harness = &mut scene.harness;
        rest(harness);
        let pages: Vec<_> = harness
            .state()
            .app()
            .rail()
            .iter()
            .map(|page| (page.id.clone(), page.title.clone()))
            .collect();
        let titles: Vec<_> = pages.iter().map(|(_, title)| title.as_str()).collect();
        if plugins == Plugins::On {
            for title in [
                "Files", "Tasks", "Calendar", "Projects", "Chat", "Orbs", "Graph",
            ] {
                assert!(titles.contains(&title), "{title} isn't in {titles:?}");
            }
        } else {
            assert_eq!(titles, ["Files"], "plugins {plugins:?}");
        }
        for (id, title) in pages {
            harness
                .state_mut()
                .app_mut()
                .open_page(&id, OpenAs::Preview);
            rest(harness);
            assert_eq!(errors(harness), [""; 0], "{title}, plugins {plugins:?}");
        }
    }
}

/// The walk would notice: a picture that isn't one shows an error.
#[test]
fn a_file_that_cant_be_drawn_counts_as_an_error() {
    let stage = Stage::workspace("Garden");
    stage.write("Broken.png", "not a picture");
    let mut scene = window(stage, Plugins::Missing).unwrap();
    let app: &mut App = scene.harness.state_mut().app_mut();
    app.open_file("Broken.png", OpenAs::Preview);
    wait_until(&mut scene.harness, |harness| !errors(harness).is_empty());
}
