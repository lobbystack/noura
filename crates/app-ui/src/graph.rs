//! The graph: the workspace's files as dots and their links as lines, on
//! a plane you pan, zoom and pull at. `app-core` places the dots in the
//! background; this draws them, and draws nothing while nothing moves.
//!
//! Lines, dots and light go into one mesh with one small texture that
//! holds a disc of each size and a soft light, so a dot takes four
//! vertices, stays smooth at every size, and a picture of 5,000 files
//! takes one draw call.

use std::{collections::BTreeSet, sync::Arc};

use app_core::{
    App, OpenAs, PluginColor,
    graph::{Drag, GraphPicture, GraphWork, Point},
};
use egui::{
    Color32, Event, Galley, Id, Mesh, MouseWheelSource, MouseWheelUnit, Pos2, Rect, Response,
    Sense, Shape, Ui, Vec2, epaint::Vertex, pos2, vec2,
};

use crate::{
    common::mix,
    icons,
    theme::{
        self, HAIRLINE, ICON_SMALL, Palette, ROW_HEIGHT, SIDEBAR_SIZE, SPACE_4, SPACE_8, SPACE_12,
        SPACE_16, SPACE_24, SPACE_48, SUPPORTING_SIZE, Weight,
    },
};

/// How far the picture zooms in and out.
const ZOOM: std::ops::RangeInclusive<f32> = 0.04..=6.0;
/// The most a small workspace grows to fill the page.
const FIT_ZOOM: f32 = 2.5;
/// How fast things ease to where they go, per second.
const MOVE: f32 = 11.0;
const LIGHT: f32 = 16.0;
/// The kind that stands for files with no links, in the legend.
const UNLINKED: &str = "unlinked";
const MISSING: &str = "missing";

/// One graph in one tab.
pub(crate) struct GraphView {
    work: Option<GraphWork>,
    version: u64,
    done: bool,
    picture: Arc<GraphPicture>,
    /// Where each dot goes, and where it is on its way there.
    places: Arc<Vec<Point>>,
    shown: Vec<Point>,
    /// The dots, those with the most links first.
    ranked: Vec<u32>,
    /// How lit each dot is while something is pointed at or searched.
    light: Vec<f32>,
    /// How much of its name each dot shows.
    names: Vec<f32>,
    sizes: Vec<Vec2>,
    sides: Vec<Side>,
    /// The fewest links of a file whose name shows larger.
    major: u32,
    /// Where the controls are.
    bars: [Rect; 2],
    dimmed: f32,
    appeared: f32,
    page: Option<Rect>,
    camera: Camera,
    /// Where the camera goes by itself, until you take over.
    aim: Option<Camera>,
    /// Whether the camera shows everything, until you take over, and
    /// whether it has to look again.
    fits: bool,
    refit: bool,
    pointed: Option<u32>,
    drag: Option<Drag>,
    grab: Vec2,
    glide: Vec2,
    query: String,
    hidden: BTreeSet<String>,
    visible: Vec<bool>,
    stale: bool,
}

/// What the page shows: the plane's point in the middle and how large.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Camera {
    center: Vec2,
    zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            center: Vec2::ZERO,
            zoom: 1.0,
        }
    }
}

impl Camera {
    fn screen(self, page: Rect, at: Point) -> Pos2 {
        page.center() + (vec2(at[0], at[1]) - self.center) * self.zoom
    }

    fn plane(self, page: Rect, at: Pos2) -> Vec2 {
        self.center + (at - page.center()) / self.zoom
    }
}

/// What color a kind of file draws in.
fn kind_color(ctx: &egui::Context, palette: &Palette, kind: &str) -> Color32 {
    let color = match kind {
        "note" => return palette.brand,
        "task" => PluginColor::Green,
        "project" => PluginColor::Orange,
        "event" => PluginColor::Red,
        "transcription" => PluginColor::Blue,
        "person" => PluginColor::Yellow,
        _ => PluginColor::Gray,
    };
    // A page of dots holds far more color than a button does, so each
    // leans a little toward Noura's own and they read as one set.
    let color = mix(theme::plugin_color(ctx, color), palette.brand, 0.14);
    mix(color, palette.background, 0.06)
}

fn kind_name(lang: app_core::i18n::Lang, kind: &str) -> String {
    match kind {
        "note" => lang.pick("Notes", "Notes", "Notas").into(),
        "task" => lang.pick("Tasks", "Tâches", "Tareas").into(),
        "project" => lang.pick("Projects", "Projets", "Proyectos").into(),
        "event" => lang.pick("Events", "Événements", "Eventos").into(),
        "transcription" => lang
            .pick("Transcriptions", "Transcriptions", "Transcripciones")
            .into(),
        "file" => lang.pick("Files", "Fichiers", "Archivos").into(),
        MISSING => lang.pick("Missing", "Manquants", "Faltan").into(),
        UNLINKED => lang.pick("Unlinked", "Sans lien", "Sin enlaces").into(),
        other => {
            let mut letters = other.chars();
            letters
                .next()
                .map(|first| first.to_uppercase().collect::<String>() + letters.as_str())
                .unwrap_or_default()
        }
    }
}

/// `amount` of the way to a target after `seconds`, at `rate` a second.
fn ease(rate: f32, seconds: f32) -> f32 {
    1.0 - (-rate * seconds).exp()
}

fn smooth(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

/// The texture lines, dots and light draw from.
#[derive(Clone)]
struct Atlas {
    texture: egui::TextureHandle,
    /// Each disc's radius and width in pixels, and where it is.
    discs: Arc<Vec<(f32, f32, Rect)>>,
    light: Rect,
    white: Pos2,
}

impl Atlas {
    const SIDE: usize = 256;
    /// The width of the soft light.
    const LIGHT: usize = 96;

    /// The atlas `ctx`'s windows share.
    fn of(ctx: &egui::Context) -> Self {
        let id = Id::unique("graph-atlas");
        if let Some(atlas) = ctx.data(|data| data.get_temp::<Self>(id)) {
            return atlas;
        }
        let atlas = Self::new(ctx);
        ctx.data_mut(|data| data.insert_temp(id, atlas.clone()));
        atlas
    }

    fn new(ctx: &egui::Context) -> Self {
        let side = Self::SIDE as f32;
        let mut image = egui::ColorImage::filled([Self::SIDE, Self::SIDE], Color32::TRANSPARENT);
        let mut stamp = |x: usize, y: usize, width: usize, alpha: &dyn Fn(f32) -> f32| {
            let middle = width as f32 / 2.0;
            for row in 0..width {
                for column in 0..width {
                    let away = (column as f32 + 0.5 - middle).hypot(row as f32 + 0.5 - middle);
                    let alpha = (alpha(away).clamp(0.0, 1.0) * 255.0).round() as u8;
                    image.pixels[(y + row) * Self::SIDE + x + column] =
                        Color32::from_white_alpha(alpha);
                }
            }
            Rect::from_min_size(
                pos2(x as f32 / side, y as f32 / side),
                Vec2::splat(width as f32 / side),
            )
        };
        stamp(0, 0, 4, &|_| 1.0);
        let reach = Self::LIGHT as f32 / 2.0;
        // Falls like light does: fast, then slowly, to nothing at the edge.
        let light = stamp(8, 0, Self::LIGHT, &|away| {
            let away = (away / reach).min(1.0);
            (1.0 - away * away).powi(3) * (1.0 - 0.35 * away)
        });
        let mut discs = Vec::new();
        let (mut x, mut y, mut row) = (8 + Self::LIGHT + 2, 0, 0);
        for step in 0.. {
            let radius = 2.0_f32.powf(step as f32 / 4.0);
            if radius > 23.0 {
                break;
            }
            let width = (radius * 2.0).ceil() as usize + 3;
            if x + width > Self::SIDE {
                x = if y + row < Self::LIGHT {
                    8 + Self::LIGHT + 2
                } else {
                    0
                };
                y += row + 2;
                row = 0;
            }
            let uv = stamp(x, y, width, &|away| radius + 0.5 - away);
            discs.push((radius, width as f32, uv));
            x += width + 2;
            row = row.max(width);
        }
        Self {
            texture: ctx.load_texture("graph", image, egui::TextureOptions::LINEAR),
            discs: Arc::new(discs),
            light,
            white: pos2(2.0 / side, 2.0 / side),
        }
    }
}

/// The side of its dot a name is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Below,
    Right,
    Left,
    Above,
}

impl Side {
    fn place(self, dot: Pos2, radius: f32, size: Vec2) -> Rect {
        let at = match self {
            Self::Below => vec2(-size.x / 2.0, radius + 3.0),
            Self::Above => vec2(-size.x / 2.0, -radius - 3.0 - size.y),
            Self::Right => vec2(radius + 6.0, -size.y / 2.0),
            Self::Left => vec2(-radius - 6.0 - size.x, -size.y / 2.0),
        };
        Rect::from_min_size(dot + at, size)
    }
}

/// Draws lines and dots into one mesh.
struct Brush {
    mesh: Mesh,
    atlas: Atlas,
    scale: f32,
}

impl Brush {
    fn new(ctx: &egui::Context) -> Self {
        let atlas = Atlas::of(ctx);
        Self {
            mesh: Mesh::with_texture(atlas.texture.id()),
            atlas,
            scale: ctx.pixels_per_point(),
        }
    }

    fn vertex(&mut self, pos: Pos2, color: Color32) {
        self.mesh.vertices.push(Vertex {
            pos,
            uv: self.atlas.white,
            color,
        });
    }

    /// A line that fades from one color to another, with soft edges a
    /// pixel wide.
    fn line(&mut self, from: Pos2, to: Pos2, width: f32, colors: [Color32; 2]) {
        let along = to - from;
        let length = along.length();
        if length < 0.01 {
            return;
        }
        let pixel = 1.0 / self.scale;
        // Thinner than a pixel, it gets fainter instead.
        let strength = (width / pixel).min(1.0);
        let half = (width - pixel).max(0.0) / 2.0;
        let normal = vec2(-along.y, along.x) / length;
        let base = self.mesh.vertices.len() as u32;
        for (at, color) in [(from, colors[0]), (to, colors[1])] {
            let color = color.gamma_multiply(strength);
            self.vertex(at - normal * (half + pixel), Color32::TRANSPARENT);
            self.vertex(at - normal * half, color);
            self.vertex(at + normal * half, color);
            self.vertex(at + normal * (half + pixel), Color32::TRANSPARENT);
        }
        for side in 0..3 {
            let (a, b) = (base + side, base + side + 4);
            self.mesh
                .indices
                .extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }

    fn dot(&mut self, at: Pos2, radius: f32, color: Color32) {
        let pixels = radius * self.scale;
        if let Some((r, w, uv)) = self
            .atlas
            .discs
            .iter()
            .find(|(r, ..)| pixels <= r * 2.0_f32.powf(0.25))
        {
            let side = pixels * w / (self.scale * r);
            self.mesh
                .add_rect_with_uv(Rect::from_center_size(at, Vec2::splat(side)), *uv, color);
            return;
        }
        let pixel = 0.5 / self.scale;
        self.rings(
            at,
            &[
                (radius - pixel, color),
                (radius + pixel, Color32::TRANSPARENT),
            ],
            color,
        );
    }

    /// A circle outline.
    fn ring(&mut self, at: Pos2, radius: f32, width: f32, color: Color32) {
        let pixel = 0.5 / self.scale;
        let clear = Color32::TRANSPARENT;
        self.rings(
            at,
            &[
                (radius - width / 2.0 - pixel, clear),
                (radius - width / 2.0 + pixel, color),
                (radius + width / 2.0 - pixel, color),
                (radius + width / 2.0 + pixel, clear),
            ],
            clear,
        );
    }

    /// A soft light around a dot.
    fn glow(&mut self, at: Pos2, radius: f32, color: Color32) {
        self.mesh.add_rect_with_uv(
            Rect::from_center_size(at, Vec2::splat(radius * 2.0)),
            self.atlas.light,
            color,
        );
    }

    /// Colors at growing distances from a middle.
    fn rings(&mut self, at: Pos2, rings: &[(f32, Color32)], middle: Color32) {
        let widest = rings.last().map_or(0.0, |(radius, _)| *radius) * self.scale;
        let sides = ((widest.sqrt() * 7.0) as u32).clamp(12, 120);
        let base = self.mesh.vertices.len() as u32;
        self.vertex(at, middle);
        for side in 0..sides {
            let turn = Vec2::angled(side as f32 / sides as f32 * std::f32::consts::TAU);
            for (radius, color) in rings {
                self.vertex(at + turn * radius.max(0.0), *color);
            }
        }
        let count = rings.len() as u32;
        for side in 0..sides {
            let (a, b) = (
                base + 1 + side * count,
                base + 1 + (side + 1) % sides * count,
            );
            self.mesh.indices.extend_from_slice(&[base, a, b]);
            for ring in 0..count - 1 {
                self.mesh.indices.extend_from_slice(&[
                    a + ring,
                    a + ring + 1,
                    b + ring,
                    a + ring + 1,
                    b + ring + 1,
                    b + ring,
                ]);
            }
        }
    }
}

impl Default for GraphView {
    fn default() -> Self {
        Self {
            work: None,
            version: 0,
            done: false,
            picture: Arc::default(),
            places: Arc::default(),
            shown: Vec::new(),
            ranked: Vec::new(),
            light: Vec::new(),
            names: Vec::new(),
            sizes: Vec::new(),
            sides: Vec::new(),
            major: 0,
            bars: [Rect::NOTHING; 2],
            dimmed: 0.0,
            appeared: 0.0,
            page: None,
            camera: Camera::default(),
            aim: None,
            fits: false,
            refit: false,
            pointed: None,
            drag: None,
            grab: Vec2::ZERO,
            glide: Vec2::ZERO,
            query: String::new(),
            hidden: BTreeSet::new(),
            visible: Vec::new(),
            stale: false,
        }
    }
}

impl GraphView {
    /// A graph of a picture that is placed already, for tests and
    /// measurements.
    #[doc(hidden)]
    pub(crate) fn placed(picture: GraphPicture, places: Vec<Point>) -> Self {
        let mut view = Self {
            appeared: 1.0,
            ..Self::default()
        };
        view.take(Arc::new(picture), Arc::new(places), true);
        view
    }

    fn take(&mut self, picture: Arc<GraphPicture>, places: Arc<Vec<Point>>, done: bool) {
        if !Arc::ptr_eq(&self.picture, &picture) {
            let count = picture.files.len();
            self.ranked = (0..count as u32).collect();
            self.ranked.sort_by_key(|node| {
                let node = *node as usize;
                (
                    std::cmp::Reverse(picture.degrees[node]),
                    picture.graph.ids[node],
                )
            });
            self.shown = places.to_vec();
            self.light = vec![1.0; count];
            self.names = vec![0.0; count];
            self.sizes = vec![Vec2::ZERO; count];
            self.sides = vec![Side::Below; count];
            // One file in thirty, and only those that gather others.
            self.major = self
                .ranked
                .get(count / 30)
                .map_or(5, |node| picture.degrees[*node as usize].max(5));
            self.picture = picture;
            self.pointed = None;
            self.drag = None;
            self.fits = true;
            self.aim = None;
            self.stale = true;
        }
        self.places = places;
        self.done = done;
        self.refit = self.fits;
    }

    /// Follow the background work, and leave out what the legend hides.
    fn follow(&mut self, ui: &Ui, app: Option<&App>) {
        if self.work.is_none()
            && self.picture.files.is_empty()
            && let Some(app) = app
        {
            self.work = app.start_graph();
        }
        if let Some(work) = &self.work {
            let now = work.now();
            if now.version != self.version {
                let first = self.version == 0;
                self.version = now.version;
                self.take(now.picture, now.places, now.done);
                self.leave_out();
                if first && let Some(aim) = self.fit(ui.max_rect()) {
                    self.camera = aim;
                }
            }
            if self.done {
                self.work = None;
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
        self.leave_out();
    }

    /// Work out which dots show, when the picture or the legend changed.
    fn leave_out(&mut self) {
        if std::mem::take(&mut self.stale) || self.visible.len() != self.picture.files.len() {
            self.visible = self
                .picture
                .files
                .iter()
                .zip(&self.picture.degrees)
                .map(|(file, links)| {
                    !self.hidden.contains(&file.kind)
                        && (*links > 0 || !self.hidden.contains(UNLINKED))
                })
                .collect();
        }
    }

    fn is_visible(&self, node: u32) -> bool {
        self.visible[node as usize]
    }

    /// The camera that shows every visible dot, clear of the controls.
    fn fit(&self, page: Rect) -> Option<Camera> {
        self.around(page, |node| self.is_visible(node), FIT_ZOOM)
    }

    fn around(&self, page: Rect, of: impl Fn(u32) -> bool, most: f32) -> Option<Camera> {
        let mut bounds = Rect::NOTHING;
        for node in 0..self.places.len() as u32 {
            if of(node) {
                let [x, y] = self.places[node as usize];
                bounds.extend_with(pos2(x, y));
            }
        }
        if !bounds.is_finite() {
            return None;
        }
        // Room for the names under the lowest dots and the legend.
        let room = page.size() - vec2(SPACE_48 * 3.0, SPACE_48 * 2.0 + SPACE_24);
        let zoom = (room.x / bounds.width().max(1.0))
            .min(room.y / bounds.height().max(1.0))
            .clamp(*ZOOM.start(), most);
        Some(Camera {
            center: bounds.center().to_vec2() + vec2(0.0, SPACE_12 / zoom),
            zoom,
        })
    }

    fn radius(&self, node: u32) -> f32 {
        // Dots grow slower than the plane, so a far view keeps them and a
        // near one doesn't fill with discs.
        let zoom = self.camera.zoom;
        let grown = if zoom < 1.0 {
            zoom.powf(0.74)
        } else {
            zoom.powf(0.62)
        };
        (self.picture.graph.radii[node as usize] * grown).max(1.15)
    }

    /// The dot at `at`, with a little room around small ones.
    fn at(&self, page: Rect, at: Pos2) -> Option<u32> {
        let mut best = None;
        for node in 0..self.shown.len() as u32 {
            if !self.is_visible(node) {
                continue;
            }
            let away = self
                .camera
                .screen(page, self.shown[node as usize])
                .distance(at);
            let reach = (self.radius(node) + 4.0).max(9.0);
            if away < reach && best.is_none_or(|(least, _)| away < least) {
                best = Some((away, node));
            }
        }
        best.map(|(_, node)| node)
    }

    /// Move the camera as the pointer, wheel and trackpad ask.
    fn navigate(&mut self, ui: &Ui, page: Rect, canvas: &Response, seconds: f32) -> bool {
        let still = theme::prefers_reduced_motion(ui.ctx());
        let mut moved = false;
        if let Some(pointer) = canvas.hover_pos() {
            let (mut zoom, scroll, wheel) = ui.input(|input| {
                let wheel: f32 = input
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        Event::MouseWheel {
                            source: MouseWheelSource::Wheel,
                            unit,
                            delta,
                            ..
                        }
                        | Event::MouseWheel {
                            source: MouseWheelSource::Unknown,
                            unit: unit @ (MouseWheelUnit::Line | MouseWheelUnit::Page),
                            delta,
                            ..
                        } => Some(match unit {
                            MouseWheelUnit::Point => delta.y / 40.0,
                            _ => delta.y,
                        }),
                        _ => None,
                    })
                    .sum();
                (input.zoom_delta(), input.smooth_scroll_delta(), wheel)
            });
            let mut pan = scroll;
            // A wheel has no sideways, so it zooms.
            if wheel != 0.0 {
                zoom *= (wheel * 0.12).exp();
                pan = Vec2::ZERO;
            }
            if zoom != 1.0 {
                let under = self.camera.plane(page, pointer);
                self.camera.zoom = (self.camera.zoom * zoom).clamp(*ZOOM.start(), *ZOOM.end());
                self.camera.center = under - (pointer - page.center()) / self.camera.zoom;
                moved = true;
            }
            if pan != Vec2::ZERO {
                self.camera.center -= pan / self.camera.zoom;
                moved = true;
            }
        }
        if canvas.dragged() && self.drag.is_none() {
            self.camera.center -= canvas.drag_delta() / self.camera.zoom;
            self.glide = ui.input(|input| input.pointer.velocity());
            moved = true;
        } else if canvas.drag_stopped() && still {
            self.glide = Vec2::ZERO;
        }
        if moved {
            self.aim = None;
            self.fits = false;
        }
        if canvas.double_clicked() && self.pointed.is_none() {
            self.fits = true;
            self.glide = Vec2::ZERO;
            self.aim = self.fit(page);
        }
        // A flick carries on and slows.
        if !canvas.dragged() && self.glide.length() > 4.0 && self.aim.is_none() {
            self.camera.center -= self.glide * seconds / self.camera.zoom;
            self.glide *= (-seconds * 6.0).exp();
            moved = true;
        }
        if std::mem::take(&mut self.refit) && self.fits {
            self.aim = self.fit(page);
        }
        if let Some(aim) = self.aim {
            let part = if still { 1.0 } else { ease(MOVE, seconds) };
            let zoom = self.camera.zoom * (aim.zoom / self.camera.zoom).powf(part);
            self.camera.center += (aim.center - self.camera.center) * part;
            self.camera.zoom = zoom;
            let away = (aim.center - self.camera.center).length() * zoom;
            if away < 0.2 && (aim.zoom / zoom - 1.0).abs() < 0.001 {
                self.camera = aim;
                self.aim = None;
            }
            moved = true;
        }
        moved
    }

    /// Ease every dot, its light and its name on their way.
    fn settle(&mut self, ui: &Ui, seconds: f32) -> bool {
        let still = theme::prefers_reduced_motion(ui.ctx());
        let part = |rate| if still { 1.0 } else { ease(rate, seconds) };
        let mut moving = false;
        if self.appeared < 1.0 && !self.picture.files.is_empty() {
            self.appeared = if still {
                1.0
            } else {
                (self.appeared + seconds / 0.55).min(1.0)
            };
            moving = true;
        }
        let step = part(9.0);
        for (shown, place) in self.shown.iter_mut().zip(self.places.iter()) {
            let away = [place[0] - shown[0], place[1] - shown[1]];
            if away[0].abs() + away[1].abs() > 0.05 {
                shown[0] += away[0] * step;
                shown[1] += away[1] * step;
                moving = true;
            } else {
                *shown = *place;
            }
        }
        let query = self.query.trim().to_lowercase();
        let focus = self.drag.as_ref().map(Drag::node).or(self.pointed);
        let wanted = if focus.is_some() || !query.is_empty() {
            1.0
        } else {
            0.0
        };
        let step = part(LIGHT);
        if (self.dimmed - wanted).abs() > 0.004 {
            self.dimmed += (wanted - self.dimmed) * step;
            moving = true;
        } else {
            self.dimmed = wanted;
        }
        if wanted == 0.0 {
            return moving;
        }
        let near = focus.map(|node| self.picture.near.of(node));
        let mut lit = vec![false; self.light.len()];
        match near {
            Some(near) => {
                for node in near {
                    lit[*node as usize] = true;
                }
                if let Some(node) = focus {
                    lit[node as usize] = true;
                }
            }
            None => {
                for (lit, file) in lit.iter_mut().zip(&self.picture.files) {
                    *lit = file.label.to_lowercase().contains(&query);
                }
            }
        }
        // From rest, everything was equally lit, so the light goes where
        // it's wanted at once and the dimming fades in.
        let step = if self.dimmed < 0.3 { 1.0 } else { step };
        for (light, lit) in self.light.iter_mut().zip(lit) {
            let wanted = f32::from(u8::from(lit));
            if (*light - wanted).abs() > 0.004 {
                *light += (wanted - *light) * step;
                moving = true;
            } else {
                *light = wanted;
            }
        }
        moving
    }

    /// How strongly a dot shows, from 0 to 1.
    fn strength(&self, node: u32) -> f32 {
        1.0 - self.dimmed * (1.0 - self.light[node as usize]) * 0.8
    }

    fn draw(&mut self, ui: &mut Ui, page: Rect, seconds: f32) -> bool {
        let ctx = ui.ctx().clone();
        let palette = Palette::of(&ctx);
        let dark = ctx.theme() == egui::Theme::Dark;
        let mut brush = Brush::new(&ctx);
        let picture = self.picture.clone();
        let colors: Vec<Color32> = {
            let mut known: Vec<(&str, Color32)> = Vec::new();
            picture
                .files
                .iter()
                .map(|file| {
                    if let Some((_, color)) = known.iter().find(|(kind, _)| *kind == file.kind) {
                        return *color;
                    }
                    let color = kind_color(&ctx, &palette, &file.kind);
                    known.push((&file.kind, color));
                    color
                })
                .collect()
        };
        let arrive = smooth(self.appeared);
        let camera = Camera {
            zoom: self.camera.zoom * (0.95 + 0.05 * arrive),
            ..self.camera
        };
        let points: Vec<Pos2> = self
            .shown
            .iter()
            .map(|at| camera.screen(page, *at))
            .collect();
        let focus = self.drag.as_ref().map(Drag::node).or(self.pointed);
        let searching = focus.is_none() && !self.query.trim().is_empty();
        let zoom = camera.zoom;

        // Soft light behind the most linked files.
        let glow = if dark { 0.20 } else { 0.13 };
        for node in self.ranked.iter().take(80).rev() {
            let index = *node as usize;
            let links = picture.degrees[index] as f32;
            let radius = self.radius(*node);
            if !self.visible[index] || links < 4.0 || radius < 2.5 {
                continue;
            }
            let reach = radius * (3.2 + (links / 6.0).min(2.0));
            if !page.expand(reach).contains(points[index]) {
                continue;
            }
            let part = glow * ((links - 3.0) / 9.0).min(1.0) * self.strength(*node) * arrive;
            brush.glow(points[index], reach, colors[index].gamma_multiply(part));
        }

        // The more lines, the fainter each.
        let count = picture.graph.links.len() as f32;
        let crowd = ((count / 60.0).max(1.0).ln() / 5.5).min(1.0);
        let base = if dark {
            0.27 - 0.11 * crowd
        } else {
            0.25 - 0.11 * crowd
        };
        let width = (1.15 * zoom.powf(0.4)).clamp(0.62, 1.6);
        let neutral = palette.foreground;
        let inside = page.expand(2.0);
        let mut lit_lines = Vec::new();
        for [a, b] in &picture.graph.links {
            let (i, j) = (*a as usize, *b as usize);
            if !self.visible[i] || !self.visible[j] {
                continue;
            }
            let (from, to) = (points[i], points[j]);
            if !inside.intersects(Rect::from_two_pos(from, to)) {
                continue;
            }
            // A line through the thing pointed at lights up; between two
            // other lit dots it stays back.
            let lit = match focus {
                Some(focus) if *a == focus || *b == focus => {
                    self.light[i].min(self.light[j]) * self.dimmed
                }
                Some(_) => 0.0,
                None if searching => self.light[i].min(self.light[j]) * self.dimmed * 0.6,
                None => 0.0,
            };
            // Long lines cross the picture, so they stand further back.
            let length = (from - to).length() / zoom;
            let far = (130.0 / length.max(1.0)).sqrt().clamp(0.34, 1.0);
            let quiet = 1.0 - self.dimmed * 0.72;
            let part = base * far * quiet * arrive;
            if lit > 0.01 {
                lit_lines.push((i, j, lit));
            }
            let tint = |index: usize| mix(neutral, colors[index], 0.5).gamma_multiply(part);
            brush.line(from, to, width, [tint(i), tint(j)]);
        }
        for (i, j, lit) in lit_lines {
            let tint = |index: usize| colors[index].gamma_multiply(0.75 * lit);
            brush.line(
                points[i],
                points[j],
                width.max(1.0) * 1.35,
                [tint(i), tint(j)],
            );
        }

        // Each dot clears a thin ring of page around it, so lines end
        // short of it and near dots stay apart.
        for node in self.ranked.iter().rev() {
            let index = *node as usize;
            if !self.visible[index] {
                continue;
            }
            let pointed = focus == Some(*node);
            let grown = if pointed {
                1.0 + 0.14 * self.dimmed
            } else {
                1.0
            };
            let radius = self.radius(*node) * grown * (0.7 + 0.3 * arrive);
            let at = points[index];
            if !page.expand(radius + 4.0).contains(at) {
                continue;
            }
            let links = picture.degrees[index];
            let depth = match links {
                0 => 0.5,
                1..=2 => 0.84,
                _ => 1.0,
            };
            let strength = self.strength(*node) * depth * arrive;
            let color = mix(palette.background, colors[index], strength);
            let clear = (radius * 0.22).clamp(0.6, 2.4);
            if radius > 1.6 {
                brush.dot(at, radius + clear, palette.background);
            }
            if picture.files[index].path.is_none() {
                let line = (radius * 0.28).clamp(0.8, 1.5);
                brush.ring(at, (radius - line / 2.0).max(1.0), line, color);
            } else {
                brush.dot(at, radius, color);
            }
            if pointed {
                let reach = radius + clear + 2.5 * self.dimmed;
                brush.ring(
                    at,
                    reach,
                    1.5,
                    colors[index].gamma_multiply(0.45 * self.dimmed),
                );
            }
        }
        let painter = ui.painter_at(page);
        painter.add(Shape::mesh(brush.mesh));
        self.draw_names(ui, page, &points, focus, searching, seconds, arrive)
    }

    /// Names beside the dots: the most linked first and larger, each only
    /// where it covers no dot and no other name, and all of them fading
    /// rather than popping.
    #[allow(clippy::too_many_arguments, reason = "one caller, in one frame")]
    fn draw_names(
        &mut self,
        ui: &Ui,
        page: Rect,
        points: &[Pos2],
        focus: Option<u32>,
        searching: bool,
        seconds: f32,
        arrive: f32,
    ) -> bool {
        /// How many names show at once at most.
        const MOST: usize = 70;
        let ctx = ui.ctx();
        let palette = Palette::of(ctx);
        let picture = self.picture.clone();
        let alone = focus.is_some() || searching;
        let order: Vec<u32> = match focus {
            Some(node) => {
                let mut near = picture.near.of(node).to_vec();
                near.sort_by_key(|node| std::cmp::Reverse(picture.degrees[*node as usize]));
                std::iter::once(node).chain(near).collect()
            }
            None if searching => self
                .ranked
                .iter()
                .copied()
                .filter(|node| self.light[*node as usize] > 0.5)
                .collect(),
            // A name needs a dot large enough to belong to.
            None => {
                let least = if points.len() <= 60 { 0.0 } else { 4.3 };
                self.ranked
                    .iter()
                    .copied()
                    .take_while(|node| self.radius(*node) >= least)
                    .filter(|node| page.contains(points[*node as usize]))
                    .take(700)
                    .collect()
            }
        };
        // Names keep clear of the dots that show, or of the lit ones when
        // the rest are dim, and of the controls.
        let mut taken = Taken::default();
        let mut dots = Taken::default();
        for bar in self.bars {
            taken.add(bar.expand(SPACE_4));
        }
        let clear = |node: u32| {
            Rect::from_center_size(
                points[node as usize],
                Vec2::splat(self.radius(node) * 1.8 + 2.0),
            )
        };
        if alone {
            for node in &order {
                taken.add(clear(*node));
            }
        } else {
            for node in 0..points.len() as u32 {
                if self.visible[node as usize] && page.contains(points[node as usize]) {
                    // A large dot weighs more than the small ones.
                    for _ in 0..if self.is_major(node as usize) { 4 } else { 1 } {
                        dots.add(clear(node));
                    }
                }
            }
        }
        let mut wanted = vec![false; points.len()];
        let mut shown = 0;
        for node in &order {
            let index = *node as usize;
            if !self.visible[index] || !page.contains(points[index]) {
                continue;
            }
            if shown == MOST {
                break;
            }
            let pointed = focus == Some(*node);
            if self.sizes[index] == Vec2::ZERO {
                self.sizes[index] = self.name(ui, index).size();
            }
            let size = self.sizes[index];
            let radius = self.radius(*node) + if pointed { 3.0 } else { 0.0 };
            // Under the dot by choice; beside a pointed one's neighbours,
            // on the side away from it.
            let mut sides = [Side::Below, Side::Right, Side::Left, Side::Above];
            if let Some(focus) = focus.filter(|focus| focus != node) {
                let away = points[index] - points[focus as usize];
                let across = if away.x < 0.0 {
                    Side::Left
                } else {
                    Side::Right
                };
                let along = if away.y < 0.0 {
                    Side::Above
                } else {
                    Side::Below
                };
                sides = if away.x.abs() > away.y.abs() * 0.7 {
                    [across, along, Side::Below, Side::Above]
                } else {
                    [along, across, Side::Right, Side::Left]
                };
            }
            // A name stays on its side while it has room there, so it
            // doesn't jump about as the picture moves.
            if self.names[index] > 0.01 {
                sides.sort_by_key(|side| *side != self.sides[index]);
            }
            let room = if alone {
                vec2(3.0, 0.0)
            } else {
                vec2(3.0, 2.0)
            };
            let free = |side: &Side| {
                let rect = side.place(points[index], radius, size);
                page.contains_rect(rect) && !taken.hits(rect.expand2(room))
            };
            // The few names that tell the picture's parts apart may cover
            // small dots, on the side with the fewest.
            let found = if !alone && self.is_major(index) {
                sides
                    .into_iter()
                    .filter(free)
                    .min_by_key(|side| dots.count(side.place(points[index], radius, size)))
            } else {
                sides.into_iter().find(|side| {
                    free(side) && !dots.hits(side.place(points[index], radius, size).expand2(room))
                })
            };
            let side = match found {
                // The pointed dot's own name stays put while it's held.
                _ if pointed && self.names[index] > 0.01 => self.sides[index],
                Some(side) => side,
                None if pointed => Side::Below,
                None => continue,
            };
            // A name changes sides unseen.
            if side != self.sides[index] && self.names[index] > 0.01 {
                continue;
            }
            self.sides[index] = side;
            taken.add(side.place(points[index], radius, size));
            wanted[index] = true;
            shown += 1;
        }
        let still = theme::prefers_reduced_motion(ctx);
        let step = if still { 1.0 } else { ease(12.0, seconds) };
        let mut moving = false;
        let painter = ui.painter_at(page);
        for node in self.ranked.iter().rev() {
            let index = *node as usize;
            let aim = f32::from(u8::from(wanted[index]));
            let part = &mut self.names[index];
            if *part == 0.0 && aim == 0.0 {
                continue;
            }
            if (*part - aim).abs() > 0.01 {
                *part += (aim - *part) * step;
                moving = true;
            } else {
                *part = aim;
            }
            let part = self.names[index] * arrive;
            if part <= 0.01 || !self.visible[index] {
                continue;
            }
            let pointed = focus == Some(*node);
            let color = if pointed || self.is_major(index) {
                palette.foreground
            } else {
                mix(palette.muted_foreground, palette.foreground, 0.25)
            };
            let galley = self.name(ui, index);
            let radius = self.radius(*node) + if pointed { 3.0 } else { 0.0 };
            let at = self.sides[index]
                .place(points[index], radius, galley.size())
                .min;
            // A thin edge of page around the letters keeps them clear of
            // the lines behind them.
            let edge = palette.background.gamma_multiply(part * 0.8);
            for step in 0..8 {
                let turn = Vec2::angled(step as f32 * std::f32::consts::FRAC_PI_4) * 1.5;
                painter.galley_with_override_text_color(at + turn, galley.clone(), edge);
            }
            painter.galley_with_override_text_color(at, galley, color.gamma_multiply(part));
        }
        moving
    }

    /// Whether a file is one of the few that name a part of the picture.
    fn is_major(&self, index: usize) -> bool {
        self.picture.degrees[index] >= self.major
    }

    fn name(&self, ui: &Ui, index: usize) -> Arc<Galley> {
        let label = &self.picture.files[index].label;
        let text = if label.chars().count() > 34 {
            let cut: String = label.chars().take(32).collect();
            format!("{}\u{2026}", cut.trim_end())
        } else {
            label.clone()
        };
        let font = if self.is_major(index) {
            theme::font(ui.ctx(), SIDEBAR_SIZE, Weight::Semibold)
        } else {
            theme::font(ui.ctx(), SUPPORTING_SIZE, Weight::Regular)
        };
        ui.painter()
            .layout_no_wrap(text, font, Color32::PLACEHOLDER)
    }

    /// The kinds the picture holds, those with the most files first.
    fn kinds(&self) -> Vec<String> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for file in &self.picture.files {
            match counts.iter_mut().find(|(kind, _)| *kind == file.kind) {
                Some((_, count)) => *count += 1,
                None => counts.push((file.kind.clone(), 1)),
            }
        }
        counts.sort_by(|(a, m), (b, n)| {
            let last = |kind: &str| kind == MISSING;
            last(a).cmp(&last(b)).then(n.cmp(m)).then(a.cmp(b))
        });
        let mut kinds: Vec<String> = counts.into_iter().map(|(kind, _)| kind).collect();
        if self.picture.degrees.contains(&0) {
            kinds.push(UNLINKED.to_owned());
        }
        kinds
    }

    /// The legend, which also turns each kind on and off.
    fn legend(&mut self, ui: &mut Ui, page: Rect) {
        let ctx = ui.ctx().clone();
        let palette = Palette::of(&ctx);
        let lang = crate::common::lang(&ctx);
        let kinds = self.kinds();
        if kinds.len() < 2 {
            return;
        }
        let font = theme::font(&ctx, SUPPORTING_SIZE, Weight::Medium);
        let names: Vec<(String, Arc<Galley>)> = kinds
            .into_iter()
            .map(|kind| {
                let name = kind_name(lang, &kind);
                let galley = ui
                    .painter()
                    .layout_no_wrap(name, font.clone(), Color32::PLACEHOLDER);
                (kind, galley)
            })
            .collect();
        const DOT: f32 = 8.0;
        let item = |galley: &Galley| SPACE_8 + DOT + SPACE_8 + galley.size().x + SPACE_8;
        let width: f32 = names.iter().map(|(_, galley)| item(galley)).sum();
        let bar = Rect::from_min_size(
            pos2(
                page.left() + SPACE_16,
                page.bottom() - SPACE_16 - ROW_HEIGHT - SPACE_4 * 2.0,
            ),
            vec2(width + SPACE_4 * 2.0, ROW_HEIGHT + SPACE_4 * 2.0),
        );
        self.bars[0] = bar;
        floating(ui, bar, &palette);
        let mut left = bar.left() + SPACE_4;
        for (kind, galley) in names {
            let rect = Rect::from_min_size(
                pos2(left, bar.top() + SPACE_4),
                vec2(item(&galley), ROW_HEIGHT),
            );
            left = rect.right();
            let id = ui.scope_id().with(("graph-kind", &kind));
            let response = ui.interact(rect, id, Sense::click());
            let on = !self.hidden.contains(&kind);
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::accesskit::Role::CheckBox,
                    true,
                    on,
                    kind_name(lang, &kind),
                )
            });
            let painter = ui.painter();
            if response.hovered() {
                painter.rect_filled(
                    rect,
                    theme::control_radius(),
                    palette.foreground.gamma_multiply(0.05),
                );
            }
            let color = if kind == UNLINKED {
                palette.muted_foreground.gamma_multiply(0.6)
            } else {
                kind_color(&ctx, &palette, &kind)
            };
            let at = pos2(rect.left() + SPACE_8 + DOT / 2.0, rect.center().y);
            if on && kind != MISSING {
                painter.circle_filled(at, DOT / 2.0, color);
            } else {
                let color = if on { color } else { color.gamma_multiply(0.5) };
                painter.circle_stroke(at, DOT / 2.0 - 0.75, egui::Stroke::new(1.5, color));
            }
            let text = if on {
                palette.foreground
            } else {
                palette.muted_foreground.gamma_multiply(0.7)
            };
            painter.galley_with_override_text_color(
                pos2(
                    at.x + DOT / 2.0 + SPACE_8,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                text,
            );
            if response.clicked() {
                if !self.hidden.remove(&kind) {
                    self.hidden.insert(kind);
                }
                self.stale = true;
            }
        }
    }

    /// The field that lights the files whose names match.
    fn search(&mut self, ui: &mut Ui, page: Rect) {
        let palette = Palette::of(ui.ctx());
        let lang = crate::common::lang(ui.ctx());
        let bar = Rect::from_min_size(
            pos2(page.right() - SPACE_16 - 208.0, page.top() + SPACE_16),
            vec2(208.0, ROW_HEIGHT + SPACE_4 * 2.0),
        );
        self.bars[1] = bar;
        floating(ui, bar, &palette);
        icons::paint(
            ui.painter(),
            icons::SEARCH,
            Rect::from_center_size(
                pos2(bar.left() + SPACE_12 + ICON_SMALL / 2.0, bar.center().y),
                Vec2::splat(ICON_SMALL),
            ),
            palette.muted_foreground,
            false,
        );
        let field = Rect::from_min_max(
            pos2(bar.left() + SPACE_12 + ICON_SMALL + SPACE_8, bar.top()),
            pos2(bar.right() - SPACE_12, bar.bottom()),
        );
        let find = lang.pick("Find", "Rechercher", "Buscar");
        let edit = egui::TextEdit::singleline(&mut self.query)
            .id(ui.scope_id().with("graph-find"))
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .hint_text(find)
            .desired_width(field.width());
        let response = ui.put(field, edit);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::SearchInput, true, find)
        });
        if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.query.clear();
        }
    }

    /// Draw the graph over the rest of `ui`, and open what you click in
    /// `app`.
    pub(crate) fn show(&mut self, ui: &mut Ui, mut app: Option<&mut App>) {
        let page = ui.available_rect_before_wrap();
        self.page = Some(page);
        self.follow(ui, app.as_deref());
        let seconds = ui.input(|input| input.stable_dt).min(0.05);
        let id: Id = ui.scope_id().with("graph");
        let canvas = ui.interact(page, id, Sense::click_and_drag());
        ui.advance_cursor_after_rect(page);
        if !self.picture.files.is_empty() {
            self.act(ui, page, &canvas, seconds, &mut app);
        }
        let mut moving = self.navigate(ui, page, &canvas, seconds);
        moving |= self.settle(ui, seconds);
        moving |= self.draw(ui, page, seconds);
        if !self.picture.files.is_empty() {
            self.legend(ui, page);
            self.search(ui, page);
        }
        if moving || self.stale {
            ui.ctx().request_repaint();
        }
    }

    /// Point at, pull and open dots.
    fn act(
        &mut self,
        ui: &Ui,
        page: Rect,
        canvas: &Response,
        seconds: f32,
        app: &mut Option<&mut App>,
    ) {
        if canvas.is_pointer_button_down_on() {
            self.glide = Vec2::ZERO;
        }
        if canvas.drag_started()
            && let Some(from) = ui.input(|input| input.pointer.press_origin())
            && let Some(node) = self.at(page, from)
        {
            self.drag = Some(Drag::new(node, &self.places, &self.picture.near));
            let at = self.places[node as usize];
            self.grab = vec2(at[0], at[1]) - self.camera.plane(page, from);
        }
        if let Some(drag) = &mut self.drag {
            let held = canvas
                .interact_pointer_pos()
                .map(|pointer| self.camera.plane(page, pointer) + self.grab);
            let node = drag.node() as usize;
            let to = held.map_or(self.places[node], |at| [at.x, at.y]);
            let places = Arc::make_mut(&mut self.places);
            let moving = drag.step(to, seconds, places);
            // The dot stays under the pointer; the rest ease behind it.
            self.shown[node] = places[node];
            if !canvas.dragged() && !moving {
                self.drag = None;
            }
            ui.ctx().request_repaint();
        }
        if !canvas.dragged() {
            self.pointed = canvas
                .hover_pos()
                .filter(|_| self.appeared >= 0.6)
                .and_then(|pointer| self.at(page, pointer));
        }
        if self.pointed.is_some() {
            ui.ctx().set_cursor_icon(if canvas.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::PointingHand
            });
        }
        if canvas.clicked()
            && let Some(node) = self.pointed
            && let Some(path) = &self.picture.files[node as usize].path
            && let Some(app) = app
        {
            let how = if ui.input(|input| input.modifiers.command) {
                OpenAs::Kept
            } else {
                OpenAs::Preview
            };
            app.open_file(path, how);
        }
    }
}

impl crate::NouraUi {
    /// Where the dot named `name` is on screen in the graph drawn last,
    /// for tests.
    #[doc(hidden)]
    pub fn graph_dot(&self, name: &str) -> Option<Pos2> {
        self.graphs.values().find_map(|view| {
            let node = view
                .picture
                .files
                .iter()
                .position(|file| file.label == name)?;
            Some(view.camera.screen(view.page?, view.shown[node]))
        })
    }
}

/// A light surface over the picture, for its few controls.
fn floating(ui: &Ui, rect: Rect, palette: &Palette) {
    let dark = ui.visuals().dark_mode;
    let corner = theme::card_radius();
    ui.painter()
        .add(theme::surface_shadow(dark).as_shape(rect, corner));
    ui.painter().rect(
        rect,
        corner,
        palette.surface,
        egui::Stroke::new(HAIRLINE, palette.border),
        egui::StrokeKind::Inside,
    );
}

/// The parts of the page that names take, in coarse columns so a check
/// looks at few of them.
#[derive(Default)]
struct Taken {
    rows: std::collections::HashMap<i32, Vec<Rect>>,
}

impl Taken {
    const ROW: f32 = 32.0;

    fn span(rect: Rect) -> std::ops::RangeInclusive<i32> {
        (rect.top() / Self::ROW).floor() as i32..=(rect.bottom() / Self::ROW).floor() as i32
    }

    fn hits(&self, rect: Rect) -> bool {
        Self::span(rect).any(|row| {
            self.rows
                .get(&row)
                .is_some_and(|row| row.iter().any(|taken| taken.intersects(rect)))
        })
    }

    /// How many it touches, about.
    fn count(&self, rect: Rect) -> usize {
        Self::span(rect)
            .filter_map(|row| self.rows.get(&row))
            .map(|row| row.iter().filter(|taken| taken.intersects(rect)).count())
            .sum()
    }

    fn add(&mut self, rect: Rect) {
        for row in Self::span(rect) {
            self.rows.entry(row).or_default().push(rect);
        }
    }
}

/// A graph on its own, outside a window, for the tests that draw and
/// time it.
#[doc(hidden)]
pub struct GraphCanvas(GraphView);

impl GraphCanvas {
    pub fn new(picture: GraphPicture, places: Vec<Point>) -> Self {
        Self(GraphView::placed(picture, places))
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.0.show(ui, None);
    }

    /// Where the most linked dot is on screen.
    pub fn largest(&self) -> Option<Pos2> {
        let node = *self.0.ranked.first()?;
        Some(
            self.0
                .camera
                .screen(self.0.page?, self.0.shown[node as usize]),
        )
    }

    /// How many dots are on screen.
    pub fn on_screen(&self) -> usize {
        let Some(page) = self.0.page else { return 0 };
        let shown = self.0.shown.iter();
        shown
            .filter(|at| page.contains(self.0.camera.screen(page, **at)))
            .count()
    }
}
