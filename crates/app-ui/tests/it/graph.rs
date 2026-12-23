//! Draws the Graph page in a real window to PNG files and to the frames of
//! a short film, and times it. All of it runs only when asked, like the
//! `renders` tests.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use app_core::{
    Platform, PluginColor,
    graph::{Dot, DotKind, GraphPicture, Picture},
};
use app_ui::graph::GraphCanvas;
use egui::{Event, Modifiers, PointerButton, Pos2, Theme, accesskit::Role, pos2, vec2};
use egui_kittest::kittest::Queryable;

use crate::{
    graph_workspaces,
    renders::{theme_name, write_png},
    support::{
        plugins::GRAPH,
        scenes::{Draw, Stage, Ui, WINDOW_SIZE, scale},
        settle,
    },
};

fn open(stage: Stage, theme: Theme) -> Ui {
    let stage = stage.platform(Platform::MacOs);
    stage
        .install(&[GRAPH], true)
        .expect("the Graph plugin is built");
    let mut harness = stage.draw(Draw::Window { theme, gpu: true }).harness;
    harness
        .get_by_role_and_label(Role::Navigation, "Pages")
        .get_by_role_and_label(Role::Link, "Graph")
        .click();
    settle(&mut harness);
    // Off the row it clicked, over nothing.
    harness.event(Event::PointerMoved(pos2(900.0, 6.0)));
    rest(&mut harness);
    harness
}

/// Let the background layout and every fade finish.
fn rest(harness: &mut Ui) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(2_500) {
        harness.step();
        std::thread::sleep(Duration::from_millis(4));
    }
}

fn shot(harness: &mut Ui, name: &str, theme: Theme) {
    let image = harness.render().expect("the window renders");
    write_png(&image, &format!("{name}-{}", theme_name(theme)));
}

/// Where the dot of `name` is on screen.
fn dot(harness: &Ui, name: &str) -> Pos2 {
    harness
        .state()
        .graph_dot(name)
        .unwrap_or_else(|| panic!("no dot is named {name}"))
}

#[test]
#[ignore = "draws the graph to PNG files, which needs a GPU"]
fn the_graph_renders() {
    let only = std::env::var("GRAPH_ONLY").unwrap_or_default();
    type Workspace = (&'static str, fn() -> Stage, &'static str);
    let workspaces: [Workspace; 3] = [
        ("12", graph_workspaces::small, "Where to eat"),
        ("150", graph_workspaces::medium, "Website relaunch"),
        ("2000", graph_workspaces::large, "Typography"),
    ];
    for (name, stage, hover) in workspaces {
        if !only.is_empty() && !only.split(',').any(|wanted| wanted == name) {
            continue;
        }
        for theme in [Theme::Light, Theme::Dark] {
            let mut harness = open(stage(), theme);
            shot(&mut harness, &format!("{name}-files"), theme);
            let at = dot(&harness, hover);
            harness.event(Event::PointerMoved(at));
            rest(&mut harness);
            shot(&mut harness, &format!("{name}-files-pointed"), theme);
            if name != "12" {
                harness.event(Event::Zoom(if name == "150" { 2.2 } else { 5.0 }));
                harness.event(Event::PointerMoved(pos2(900.0, 6.0)));
                rest(&mut harness);
                shot(&mut harness, &format!("{name}-files-near"), theme);
            }
        }
    }
}

/// A film of the graph: each step is a 60th of a second, drawn and piped
/// to ffmpeg with a pointer on top.
struct Film {
    harness: Ui,
    ffmpeg: std::process::Child,
    pointer: Pos2,
}

impl Film {
    fn new(harness: Ui, name: &str) -> Self {
        let folder = std::env::var("NOURA_RENDERS").expect("NOURA_RENDERS says where it goes");
        let [width, height] = WINDOW_SIZE.map(|side| (side * scale()) as u32);
        let ffmpeg = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
            ])
            .args(["-s", &format!("{width}x{height}"), "-r", "60", "-i", "-"])
            .args(["-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p"])
            .args(["-movflags", "+faststart", &format!("{folder}/{name}.mp4")])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("ffmpeg runs");
        Self {
            harness,
            ffmpeg,
            pointer: pos2(1010.0, 610.0),
        }
    }

    fn frame(&mut self) {
        self.harness.step();
        let mut image = self.harness.render().expect("the window renders");
        draw_pointer(&mut image, self.pointer);
        std::io::Write::write_all(self.ffmpeg.stdin.as_mut().unwrap(), image.as_raw()).unwrap();
    }

    fn hold(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0) as u32 {
            self.frame();
        }
    }

    /// Move the pointer along a slightly bent line, while `each` does more
    /// with every frame.
    fn glide(&mut self, to: Pos2, seconds: f32, bend: f32, each: impl Fn(&mut Ui)) {
        let from = self.pointer;
        let frames = (seconds * 60.0) as u32;
        for frame in 1..=frames {
            let along = frame as f32 / frames as f32;
            let eased = along * along * (3.0 - 2.0 * along);
            let side = (to - from).rot90() * bend * (along * std::f32::consts::PI).sin();
            self.pointer = from + (to - from) * eased + side;
            self.harness.event(Event::PointerMoved(self.pointer));
            each(&mut self.harness);
            self.frame();
        }
    }

    fn press(&mut self, pressed: bool) {
        self.harness.event(Event::PointerButton {
            pos: self.pointer,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        self.frame();
    }

    fn finish(mut self) {
        drop(self.ffmpeg.stdin.take());
        assert!(self.ffmpeg.wait().unwrap().success());
    }
}

/// Draw an arrow with its tip at `tip`: black with a white edge.
fn draw_pointer(image: &mut image::RgbaImage, tip: Pos2) {
    const OUTLINE: [[f32; 2]; 7] = [
        [0.0, 0.0],
        [0.0, 16.6],
        [3.9, 12.9],
        [6.4, 18.6],
        [8.9, 17.5],
        [6.4, 12.0],
        [11.7, 11.6],
    ];
    let scale = scale();
    // How far a point is inside the arrow, negative outside.
    let inside = |x: f32, y: f32| {
        let (mut nearest, mut within) = (f32::MAX, false);
        for index in 0..OUTLINE.len() {
            let ([ax, ay], [bx, by]) = (OUTLINE[index], OUTLINE[(index + 1) % OUTLINE.len()]);
            let (dx, dy) = (bx - ax, by - ay);
            let along = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            nearest = nearest.min((x - ax - dx * along).hypot(y - ay - dy * along));
            if (ay > y) != (by > y) && x < ax + dx * (y - ay) / dy {
                within = !within;
            }
        }
        if within { nearest } else { -nearest }
    };
    for row in -4..42 {
        for column in -4..30 {
            let (x, y) = (column as f32 / scale, row as f32 / scale);
            let at = (
                (tip.x * scale) as i32 + column,
                (tip.y * scale) as i32 + row,
            );
            if at.0 < 0 || at.1 < 0 || at.0 >= image.width() as i32 || at.1 >= image.height() as i32
            {
                continue;
            }
            let depth = inside(x, y) * scale;
            let white = (depth + 2.5).clamp(0.0, 1.0);
            let black = (depth + 0.5).clamp(0.0, 1.0);
            let pixel = image.get_pixel_mut(at.0 as u32, at.1 as u32);
            for channel in &mut pixel.0[..3] {
                let edge = *channel as f32 * (1.0 - white) + 255.0 * white;
                *channel = (edge * (1.0 - black)) as u8;
            }
        }
    }
}

/// `NOURA_RENDER_STEP=0.016667 NOURA_RENDERS=out cargo test -p app-ui
/// --test it graph::a_film -- --ignored`
#[test]
#[ignore = "films the graph, which needs a GPU and ffmpeg"]
fn a_film_of_the_graph() {
    // `GRAPH_THEME=dark` films it in dark.
    let dark = std::env::var("GRAPH_THEME").is_ok_and(|theme| theme == "dark");
    let theme = if dark { Theme::Dark } else { Theme::Light };
    let harness = open(graph_workspaces::medium(), theme);
    let mut film = Film::new(harness, &format!("graph-{}", theme_name(theme)));
    film.harness.event(Event::PointerMoved(film.pointer));
    film.hold(0.9);
    let hub = dot(&film.harness, "Website relaunch");
    // Toward the hub, then in on it.
    film.glide(hub + vec2(-84.0, 62.0), 0.9, 0.06, |_| {});
    let near = film.pointer;
    film.glide(near, 1.3, 0.0, |harness| harness.event(Event::Zoom(1.0118)));
    film.hold(0.7);
    let hub = dot(&film.harness, "Website relaunch");
    film.glide(hub, 0.5, 0.1, |_| {});
    film.hold(1.2);
    film.press(true);
    film.glide(hub + vec2(150.0, -70.0), 1.1, -0.16, |_| {});
    film.hold(0.5);
    film.glide(hub + vec2(60.0, 30.0), 0.9, -0.2, |_| {});
    film.press(false);
    film.hold(0.9);
    // Another app writes a note that links to the hub.
    let root = film.harness.state().app().workspace().unwrap().root();
    let root = std::path::PathBuf::from(root);
    std::fs::write(root.join("Press kit.md"), "For the [[Website relaunch]].\n").unwrap();
    film.hold(2.2);
    let note = dot(&film.harness, "Sitemap");
    film.glide(note, 0.7, 0.08, |_| {});
    film.hold(0.8);
    film.press(true);
    film.press(false);
    film.hold(1.6);
    film.finish();
}

/// Files in topics, as the layout's own benchmark makes them.
fn made_up(files: usize, links: usize) -> GraphPicture {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut roll = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let topics = (files as f64).powf(0.52).ceil() as usize;
    let linked = files - files / 8;
    let mut pairs = std::collections::BTreeSet::new();
    while pairs.len() < links {
        let a = (roll() * linked as f64) as usize;
        let topic = if roll() < 0.93 {
            a % topics
        } else {
            (roll() * topics as f64) as usize
        };
        let b = topic + topics * ((roll().powi(3) * (linked / topics) as f64) as usize);
        if a != b && b < linked {
            pairs.insert([a.min(b) as u32, a.max(b) as u32]);
        }
    }
    let kinds = [0, 0, 0, 1, 0, 2, 3];
    let kind = |id: &str, color| DotKind {
        id: id.to_owned(),
        label: id.to_owned(),
        color,
        shown: true,
    };
    GraphPicture::new(Arc::new(Picture {
        kinds: vec![
            kind("Notes", None),
            kind("Tasks", Some(PluginColor::Orange)),
            kind("Events", Some(PluginColor::Blue)),
            kind("Projects", Some(PluginColor::Green)),
        ],
        dots: (0..files)
            .map(|file| Dot {
                id: format!("{file}.md"),
                label: format!("A file named {file}"),
                kind: kinds[file % kinds.len()],
                path: Some(format!("{file}.md")),
                faint: false,
            })
            .collect(),
        lines: pairs.into_iter().map(|[from, to]| (from, to)).collect(),
    }))
}

/// `cargo test --release -p app-ui --test it graph::a_moving -- --ignored --nocapture`
#[test]
#[ignore = "times frames, which means something only in a release build"]
fn a_moving_frame_is_fast() {
    for (files, links) in [
        (500, 1_100),
        (2_000, 5_000),
        (5_000, 15_000),
        (20_000, 60_000),
    ] {
        let picture = made_up(files, links);
        let start = Instant::now();
        let places = graph_layout_arrange(&picture);
        let laid_out = start.elapsed();
        let mut canvas = GraphCanvas::new(picture, places);
        let ctx = egui::Context::default();
        app_ui::theme::install(&ctx);
        let page = egui::Rect::from_min_size(Pos2::ZERO, vec2(1_440.0, 900.0));
        let mut now = 0.0;
        for motion in ["settling", "panning", "pulling", "pointing", "zooming"] {
            let mut draws = Vec::new();
            let mut tessellates = Vec::new();
            let held = canvas.largest();
            let mut fewest = usize::MAX;
            for frame in 0..150 {
                now += 1.0 / 60.0;
                let mut input = egui::RawInput {
                    screen_rect: Some(page),
                    time: Some(now),
                    ..Default::default()
                };
                input
                    .viewports
                    .entry(egui::ViewportId::ROOT)
                    .or_default()
                    .native_pixels_per_point = Some(2.0);
                let sway = (frame as f32 / 20.0).sin();
                let middle = pos2(720.0 + 90.0 * sway, 450.0);
                match motion {
                    "panning" => input.events.extend([
                        Event::PointerMoved(middle),
                        Event::MouseWheel {
                            source: egui::MouseWheelSource::Unknown,
                            unit: egui::MouseWheelUnit::Point,
                            delta: vec2(3.0 * (frame as f32 / 20.0).cos(), 0.5),
                            phase: egui::TouchPhase::Move,
                            modifiers: Modifiers::NONE,
                        },
                    ]),
                    "pulling" => {
                        let at =
                            held.unwrap() + vec2(1.0 - (frame as f32 / 20.0).cos(), 0.0) * 40.0;
                        input.events.push(Event::PointerMoved(at));
                        if frame == 1 || frame == 149 {
                            input.events.push(Event::PointerButton {
                                pos: at,
                                button: PointerButton::Primary,
                                pressed: frame == 1,
                                modifiers: Modifiers::NONE,
                            });
                        }
                    }
                    "pointing" => input.events.push(Event::PointerMoved(middle)),
                    "zooming" => input.events.extend([
                        Event::PointerMoved(middle),
                        Event::Zoom(if frame % 100 < 50 { 1.02 } else { 1.0 / 1.02 }),
                    ]),
                    _ => {}
                }
                let start = Instant::now();
                let mut output = ctx.run_ui(input, |ui| canvas.show(ui));
                let drawn = start.elapsed();
                output.textures_delta.clear();
                let start = Instant::now();
                let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
                std::hint::black_box(meshes);
                if frame > 20 {
                    draws.push(drawn);
                    tessellates.push(start.elapsed());
                    fewest = fewest.min(canvas.on_screen());
                }
            }
            draws.sort();
            tessellates.sort();
            let of = |times: &[Duration], part: usize| times[times.len() * part / 100];
            println!(
                "{files} files, {links} links, {motion}: {:.2?} (95%: {:.2?}) + tessellate {:.2?}; {fewest}+ dots on screen; layout {laid_out:.0?}",
                of(&draws, 50),
                of(&draws, 95),
                of(&tessellates, 50),
            );
        }
    }
}

fn graph_layout_arrange(picture: &GraphPicture) -> Vec<app_core::graph::Point> {
    app_core::graph::arrange(&picture.graph, &mut |_| true).unwrap()
}

#[test]
fn a_settled_graph_asks_for_no_more_frames() {
    let picture = made_up(200, 400);
    let places = graph_layout_arrange(&picture);
    let mut canvas = GraphCanvas::new(picture, places);
    let ctx = egui::Context::default();
    app_ui::theme::install(&ctx);
    let page = egui::Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0));
    let mut delay = Duration::ZERO;
    for frame in 0..400 {
        let input = egui::RawInput {
            screen_rect: Some(page),
            time: Some(frame as f64 / 60.0),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| canvas.show(ui));
        output.textures_delta.clear();
        delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
    }
    assert!(delay > Duration::from_secs(60), "it repaints in {delay:?}");
}
