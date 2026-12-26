//! Pictures of the dialog, and its clips' frames.

use std::path::PathBuf;

use app_core::{RecentWorkspace, i18n::Lang};
use egui::{Event, Theme, Vec2, accesskit::Role, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT as _, Queryable as _},
};

use super::*;
use crate::common;

/// A step to draw.
type Draw = fn() -> Step<'static>;

/// What a picture draws from.
struct Scene {
    step: Draw,
    recents: Vec<RecentWorkspace>,
    name: String,
    plugins: [bool; OFFERS.len()],
    lang: Lang,
    pressed: Vec<Action>,
}

fn scene(step: Draw) -> Scene {
    Scene {
        step,
        recents: Vec::new(),
        name: copy::default_name(Lang::En).into(),
        plugins: OFFERS
            .each_ref()
            .map(|offer| app_core::DEFAULT_PLUGINS.contains(&offer.id)),
        lang: Lang::En,
        pressed: Vec::new(),
    }
}

fn recents() -> Vec<RecentWorkspace> {
    [
        ("Home", "~/Documents/Home"),
        ("Bakery", "~/Documents/Bakery"),
        (
            "Thesis",
            "~/Library/Mobile Documents/com~apple~CloudDocs/University/Winter/Thesis",
        ),
    ]
    .into_iter()
    .map(|(name, path)| RecentWorkspace {
        workspace_id: name.into(),
        name: name.into(),
        path: path.into(),
    })
    .collect()
}

fn create() -> Step<'static> {
    Step::Create {
        path: "~/Documents/My workspace",
        place: Place::Free,
    }
}

fn window(scene: Scene, size: Vec2, theme: Theme, scale: f32) -> Harness<'static, Scene> {
    build(builder(size, scale).wgpu(), scene, theme)
}

fn builder(size: Vec2, scale: f32) -> egui_kittest::HarnessBuilder<Scene> {
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_max_steps(400)
        .with_step_dt(1.0 / 60.0)
}

fn build(
    builder: egui_kittest::HarnessBuilder<Scene>,
    scene: Scene,
    theme: Theme,
) -> Harness<'static, Scene> {
    builder.build_ui_state(
        move |ui, scene: &mut Scene| {
            let ctx = ui.ctx().clone();
            let ready = Id::unique("ready");
            if !ctx.data(|data| data.get_temp(ready).unwrap_or(false)) {
                ctx.data_mut(|data| data.insert_temp(ready, true));
                crate::theme::install(&ctx);
                ctx.set_fonts(crate::fonts::definitions());
                ctx.set_theme(theme);
                ctx.request_discard("fonts");
                return;
            }
            common::set_lang(&ctx, scene.lang);
            common::track_focus_visible(&ctx);
            let whole = ctx.viewport_rect();
            let mut root = ui.new_child(UiBuilder::new().max_rect(whole));
            let mut view = View {
                step: (scene.step)(),
                recents: &scene.recents,
                name: &mut scene.name,
                plugins: &mut scene.plugins,
                problem: None,
                busy: false,
                waiting: false,
            };
            let pressed = show(&mut root, scene.lang, &mut view);
            scene.pressed.extend(pressed);
        },
        scene,
    )
}

fn out() -> PathBuf {
    std::env::var_os("NOURA_RENDERS").map_or_else(
        || std::env::temp_dir().join("noura-onboarding"),
        PathBuf::from,
    )
}

fn save(harness: &mut Harness<'_, Scene>, name: &str) {
    std::fs::create_dir_all(out()).unwrap();
    let image = harness.render().unwrap();
    image.save(out().join(format!("{name}.png"))).unwrap();
}

/// Let the dialog arrive. A card that shows keeps moving, so this counts
/// frames instead of waiting for the last one.
fn arrive(harness: &mut Harness<'_, Scene>) {
    for _ in 0..40 {
        harness.step();
    }
}

fn open_card(harness: &mut Harness<'_, Scene>, label: &str, frames: usize) {
    let at = harness
        .get_by_role_and_label(Role::Button, label)
        .rect()
        .center();
    harness.event(Event::PointerMoved(at));
    for _ in 0..frames {
        harness.step();
    }
}

const WINDOW: Vec2 = vec2(1200.0, 780.0);
const SMALL: Vec2 = vec2(640.0, 420.0);

#[test]
fn enter_takes_the_defaults_and_escape_goes_back() {
    let steps: [(Draw, Action, Option<Action>); 3] = [
        (|| Step::Start, Action::New, None),
        (create, Action::Continue, Some(Action::Back)),
        (
            || Step::Plugins { for_folder: false },
            Action::Finish,
            Some(Action::Back),
        ),
    ];
    for (step, main, back) in steps {
        let mut harness = build(builder(WINDOW, 1.0), scene(step), Theme::Light);
        arrive(&mut harness);
        harness.key_press(egui::Key::Enter);
        harness.run_steps(3);
        assert_eq!(harness.state().pressed, [main]);
        harness.state_mut().pressed.clear();
        harness.key_press(egui::Key::Escape);
        harness.run_steps(3);
        assert_eq!(harness.state().pressed, Vec::from_iter(back));
    }
}

#[test]
fn an_unusable_name_or_place_keeps_continue_off() {
    for place in [
        || Step::Create {
            path: "~/Documents",
            place: Place::Unnamed,
        },
        || Step::Create {
            path: "~/Documents/Home",
            place: Place::Taken,
        },
        || Step::Create {
            path: "/System/Home",
            place: Place::Refused("No access."),
        },
    ] {
        let mut harness = build(builder(WINDOW, 1.0), scene(place), Theme::Light);
        arrive(&mut harness);
        harness.key_press(egui::Key::Enter);
        harness.run_steps(3);
        assert_eq!(harness.state().pressed, []);
        let next = harness.get_by_role_and_label(Role::Button, "Continue");
        assert!(next.accesskit_node().is_disabled());
    }
}

#[test]
fn a_card_opens_at_once_after_another_and_escape_closes_only_it() {
    let step = || Step::Plugins { for_folder: false };
    let mut harness = build(builder(WINDOW, 1.0), scene(step), Theme::Light);
    arrive(&mut harness);
    let shows = |harness: &Harness<'_, Scene>| preview::shown(&harness.ctx);
    open_card(&mut harness, "About Tasks", 6);
    assert_eq!(shows(&harness), None, "it opened before the pointer rested");
    open_card(&mut harness, "About Tasks", 20);
    let (tasks, _) = shows(&harness).unwrap();
    open_card(&mut harness, "About Orbs", 2);
    let (orbs, _) = shows(&harness).unwrap();
    assert_ne!(tasks, orbs);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(shows(&harness), None);
    assert_eq!(harness.state().pressed, []);
    assert_eq!(harness.state().plugins, scene(step).plugins);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert_eq!(harness.state().pressed, [Action::Back]);
}

#[test]
fn a_card_never_covers_its_row_and_stays_in_the_window() {
    for size in [WINDOW, vec2(900.0, 600.0), SMALL] {
        for lang in [Lang::En, Lang::Fr, Lang::Es] {
            for offer in &OFFERS {
                let mut harness = build(
                    builder(size, 1.0),
                    Scene {
                        lang,
                        ..scene(|| Step::Plugins { for_folder: false })
                    },
                    Theme::Light,
                );
                arrive(&mut harness);
                let about = copy::about_name(offer.clip, lang);
                harness
                    .get_by_role_and_label(Role::Button, &about)
                    .scroll_to_me();
                arrive(&mut harness);
                open_card(&mut harness, &about, 30);
                let (_, card) = preview::shown(&harness.ctx).unwrap();
                let row = harness
                    .get_by_role_and_label(Role::Switch, copy::name(offer.clip, lang))
                    .rect();
                assert!(
                    !card.intersects(row),
                    "{about} at {size}: {card} over {row}"
                );
                let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                assert!(window.contains_rect(card), "{about} at {size}: {card}");
            }
        }
    }
}

#[test]
fn a_card_over_the_main_button_goes_as_soon_as_the_pointer_heads_there() {
    let step = || Step::Plugins { for_folder: false };
    for size in [WINDOW, SMALL] {
        let mut harness = build(builder(size, 1.0), scene(step), Theme::Light);
        arrive(&mut harness);
        open_card(&mut harness, "About Tasks", 30);
        assert!(preview::shown(&harness.ctx).is_some());
        let button = harness.get_by_role_and_label(Role::Button, "Create workspace");
        let at = button.rect().center();
        harness.event(Event::PointerMoved(at));
        harness.run_steps(2);
        assert!(preview::shown(&harness.ctx).is_none(), "at {size}");
        harness.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.event(Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(3);
        assert_eq!(harness.state().pressed, [Action::Finish], "at {size}");
    }
}

#[test]
#[ignore = "draws the dialog to PNG files, which needs a GPU"]
fn the_steps_render() {
    for (theme, look) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        let mut shots: Vec<(&str, Scene, Vec2, Option<&str>)> = vec![
            ("1-welcome", scene(|| Step::Start), WINDOW, None),
            (
                "2-welcome-recents",
                Scene {
                    recents: recents(),
                    ..scene(|| Step::Start)
                },
                WINDOW,
                None,
            ),
            ("3-create", scene(create), WINDOW, None),
            (
                "3-create-taken",
                scene(|| Step::Create {
                    path: "~/Documents/My workspace",
                    place: Place::Taken,
                }),
                WINDOW,
                None,
            ),
            (
                "4-plugins",
                scene(|| Step::Plugins { for_folder: false }),
                WINDOW,
                None,
            ),
            (
                "4-plugins-folder",
                scene(|| Step::Plugins { for_folder: true }),
                WINDOW,
                None,
            ),
            (
                "6-problem",
                Scene {
                    recents: recents().split_off(1),
                    ..scene(|| Step::Problem {
                        name: "Home",
                        why: "The folder was moved or deleted.",
                    })
                },
                WINDOW,
                None,
            ),
            ("7-small-welcome", scene(|| Step::Start), SMALL, None),
            ("7-small-create", scene(create), SMALL, None),
            (
                "7-small-plugins",
                scene(|| Step::Plugins { for_folder: false }),
                SMALL,
                None,
            ),
            (
                "7-small-plugins-card",
                scene(|| Step::Plugins { for_folder: false }),
                SMALL,
                Some("About Projects"),
            ),
        ];
        for about in [
            "Tasks",
            "Projects",
            "Calendar",
            "Graph",
            "Dictation",
            "Transcription",
            "Chat",
            "Orbs",
        ] {
            let label: &'static str = Box::leak(format!("About {about}").into_boxed_str());
            let name: &'static str =
                Box::leak(format!("5-card-{}", about.to_lowercase()).into_boxed_str());
            shots.push((
                name,
                scene(|| Step::Plugins { for_folder: false }),
                WINDOW,
                Some(label),
            ));
        }
        for (name, scene, size, card) in shots {
            let mut harness = window(scene, size, theme, 2.0);
            arrive(&mut harness);
            if let Some(label) = card {
                open_card(&mut harness, label, 330);
            }
            save(&mut harness, &format!("{name}-{look}"));
        }
    }
    for (lang, code) in [(Lang::Fr, "fr"), (Lang::Es, "es")] {
        let create: Draw = match lang {
            Lang::Fr => || Step::Create {
                path: "~/Documents/Mon espace",
                place: Place::Free,
            },
            _ => || Step::Create {
                path: "~/Documents/Mi espacio",
                place: Place::Free,
            },
        };
        let mut steps: Vec<(String, Draw, Option<String>)> = vec![
            ("welcome".into(), || Step::Start, None),
            ("welcome-recents".into(), || Step::Start, None),
            ("create".into(), create, None),
            (
                "plugins".into(),
                || Step::Plugins { for_folder: false },
                None,
            ),
        ];
        for offer in OFFERS {
            steps.push((
                format!("card-{}", offer.id),
                || Step::Plugins { for_folder: false },
                Some(copy::about_name(offer.clip, lang)),
            ));
        }
        for (name, step, card) in steps {
            let mut harness = window(
                Scene {
                    recents: if name == "welcome-recents" {
                        recents()
                    } else {
                        Vec::new()
                    },
                    lang,
                    name: copy::default_name(lang).into(),
                    ..scene(step)
                },
                WINDOW,
                Theme::Light,
                2.0,
            );
            arrive(&mut harness);
            if let Some(label) = card {
                open_card(&mut harness, &label, 330);
            }
            save(&mut harness, &format!("8-{name}-{code}"));
        }
    }
}

/// The Graph clip keeps a graph between frames, unlike the others.
#[test]
#[ignore = "draws the dialog to PNG files, which needs a GPU"]
fn the_graph_clip_holds_still_with_reduce_motion() {
    for (size, name) in [(WINDOW, "9-still-graph"), (SMALL, "9-still-graph-small")] {
        let plugins = scene(|| Step::Plugins { for_folder: false });
        let mut harness = window(plugins, size, Theme::Light, 2.0);
        arrive(&mut harness);
        harness
            .ctx
            .global_style_mut(|style| style.animation_time = 0.0);
        let label = "About Graph";
        harness
            .get_by_role_and_label(Role::Button, label)
            .scroll_to_me();
        arrive(&mut harness);
        open_card(&mut harness, label, 30);
        let before = harness.render().unwrap();
        arrive(&mut harness);
        assert!(before == harness.render().unwrap(), "{name} moves");
        save(&mut harness, name);
    }
}

/// A full run of each clip and the start of the next, beside its row, at
/// 60 frames a second and the size it shows at on a Retina display.
/// `ffmpeg -framerate 60 -i %04d.jpg` makes the movies. `NOURA_CLIPS`
/// names the clips to film, and `NOURA_STEP` keeps one frame in so many,
/// for a quick look.
#[test]
#[ignore = "draws movies' frames to JPEG files, which needs a GPU"]
fn the_clips_film() {
    let wanted = std::env::var("NOURA_CLIPS").unwrap_or_default();
    let clips: Vec<&copy::Offer> = OFFERS
        .iter()
        .filter(|offer| wanted.is_empty() || wanted.split(',').any(|id| id == offer.id))
        .collect();
    std::thread::scope(|scope| {
        for (theme, look) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
            for offer in &clips {
                scope.spawn(move || film(offer, theme, look));
            }
        }
    });
}

fn film(offer: &copy::Offer, theme: Theme, look: &str) {
    let step: usize = std::env::var("NOURA_STEP").map_or(1, |step| step.parse().unwrap());
    let folder = out().join(format!("frames-{}-{look}", offer.id));
    std::fs::create_dir_all(&folder).unwrap();
    let plugins = scene(|| Step::Plugins { for_folder: false });
    let mut harness = window(plugins, WINDOW, theme, 2.0);
    arrive(&mut harness);
    let about = copy::about_name(offer.clip, Lang::En);
    let frames = ((offer.clip.length() + 2.0) * 60.0) as usize;
    for frame in 0..frames {
        if frame == 20 {
            open_card(&mut harness, &about, 1);
        } else {
            harness.step();
        }
        if frame % step != 0 {
            continue;
        }
        let image = harness.render().unwrap();
        // The card and the dialog, in pixels.
        let image = image::imageops::crop_imm(&image, 16, 176, 1648, 1208).to_image();
        let image = image::DynamicImage::ImageRgba8(image).to_rgb8();
        let number = frame / step;
        image.save(folder.join(format!("{number:04}.jpg"))).unwrap();
    }
}

/// Settings > Plugins takes each plugin's icon and line from here.
#[test]
fn every_plugin_noura_makes_has_an_offer() {
    for (id, _) in app_core::noura_plugins() {
        assert!(super::offer_of(id).is_some(), "{id}");
    }
    assert!(super::offer_of("dictation").unwrap().icon == crate::icons::MICROPHONE);
    assert!(super::offer_of("acme").is_none());
}
