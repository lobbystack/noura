//! A plugin's graph: dots and the lines between them, on a plane you pan,
//! zoom and pull at. `app-core` places the dots in the background; this
//! draws them, and draws nothing while nothing moves.
//!
//! Lines, dots and light go into one mesh with one small texture that
//! holds a disc of each size and a soft light, so a dot takes four
//! vertices, stays smooth at every size, and a picture of 5,000 files
//! takes one draw call.

use std::{collections::HashMap, sync::Arc};

use app_core::{
    OpenAs, PluginColor,
    graph::{Dot, Drag, GraphPicture, GraphWork, Picture, Point, folded},
    i18n::Lang,
};
use egui::{
    Color32, Event, EventFilter, Galley, Id, Key, Mesh, MouseWheelSource, MouseWheelUnit, Pos2,
    Rect, Response, Sense, Shape, Ui, UiBuilder, Vec2, WidgetInfo,
    accesskit::{Action, Role},
    epaint::Vertex,
    pos2, vec2,
};

use crate::common::NodeBounds as _;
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
/// The most dots a screen reader lists. Finding narrows them.
const MOST_LISTED: usize = 200;

/// What you did in the graph.
#[derive(Default)]
pub(crate) struct Acts {
    /// The dot you opened, and how.
    pub(crate) open: Option<(Dot, OpenAs)>,
    /// A linked dot's file, whose links the opened one's path starts from.
    pub(crate) from: Option<String>,
    /// The kind you turned on or off in the legend.
    pub(crate) switched: Option<(String, bool)>,
}

/// One graph in one tab.
pub(crate) struct GraphView {
    work: Option<GraphWork>,
    version: u64,
    picture: Arc<GraphPicture>,
    /// Where each dot goes, and where it is on its way there.
    places: Arc<Vec<Point>>,
    shown: Vec<Point>,
    /// The dots, those with the most links first.
    ranked: Vec<u32>,
    /// How lit each dot is while something is pointed at or searched.
    light: Vec<f32>,
    /// How far each dot is in: a new one fades in.
    here: Vec<f32>,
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
    /// The dot the keyboard is on.
    current: Option<u32>,
    /// Whether the keyboard is in the graph and shows where.
    keyed: bool,
    drag: Option<Drag>,
    /// Where the dots were before you pulled one.
    before_drag: Arc<Vec<Point>>,
    grab: Vec2,
    glide: Vec2,
    query: String,
    /// Which dots the words searched last match.
    found: Option<(String, Vec<bool>)>,
    /// The kinds the legend turned on or off that the plugin hasn't drawn
    /// yet.
    switched: HashMap<String, bool>,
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

/// The color of a kind the plugin gives `color`: Noura's own for none.
fn kind_color(ctx: &egui::Context, palette: &Palette, color: Option<PluginColor>) -> Color32 {
    color.map_or(palette.brand, |color| tone(ctx, color))
}

/// A palette color as a page full of dots draws it: calmer than on a
/// button, and each lighter or darker than the next, so the kinds stay
/// apart for people who see red and green alike, and next to Noura's own
/// color.
fn tone(ctx: &egui::Context, color: PluginColor) -> Color32 {
    let [light, night] = match color {
        PluginColor::Red => [0xCB564E, 0xE07A72],
        PluginColor::Orange => [0xD9822B, 0xC98035],
        PluginColor::Yellow => [0xC39F2B, 0xE8D27A],
        PluginColor::Green => [0x5FA37F, 0xA8E6C2],
        PluginColor::Blue => [0x1FB2DE, 0x62C6F5],
        PluginColor::Purple => [0xA5479C, 0xE08CC0],
        PluginColor::Brown => [0x86694A, 0x94795A],
        PluginColor::Gray => [0x64646A, 0x6C6B78],
    };
    let hex: u32 = if ctx.theme() == egui::Theme::Dark {
        night
    } else {
        light
    };
    let [_, red, green, blue] = hex.to_be_bytes();
    Color32::from_rgb(red, green, blue)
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
            picture: Arc::default(),
            places: Arc::default(),
            shown: Vec::new(),
            ranked: Vec::new(),
            light: Vec::new(),
            here: Vec::new(),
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
            current: None,
            keyed: false,
            drag: None,
            before_drag: Arc::default(),
            grab: Vec2::ZERO,
            glide: Vec2::ZERO,
            query: String::new(),
            found: None,
            switched: HashMap::new(),
            visible: Vec::new(),
            stale: false,
        }
    }
}

impl GraphView {
    /// A graph of a picture that is placed already.
    pub(crate) fn placed(picture: GraphPicture, places: Vec<Point>) -> Self {
        let mut view = Self {
            appeared: 1.0,
            ..Self::default()
        };
        view.take(Arc::new(picture), Arc::new(places), true);
        view.here.fill(1.0);
        view
    }

    /// The same, before it fades in.
    pub(crate) fn arriving(picture: GraphPicture, places: Vec<Point>) -> Self {
        Self {
            appeared: 0.0,
            ..Self::placed(picture, places)
        }
    }

    /// Show `picture` with its dots at `places`. What a dot had, such as
    /// its light and the keyboard, stays with it.
    fn take(&mut self, picture: Arc<GraphPicture>, places: Arc<Vec<Point>>, whole: bool) {
        if !Arc::ptr_eq(&self.picture, &picture) {
            let count = picture.dots().len();
            self.ranked = (0..count as u32).collect();
            self.ranked.sort_by_key(|node| {
                let node = *node as usize;
                (
                    std::cmp::Reverse(picture.degrees[node]),
                    picture.graph.ids[node],
                )
            });
            let old = std::mem::replace(&mut self.picture, picture.clone());
            let same = old.graph.ids == picture.graph.ids;
            let before: HashMap<u64, u32> = if same {
                HashMap::new()
            } else {
                old.graph.ids.iter().copied().zip(0..).collect()
            };
            let was = |node: usize| {
                if same {
                    Some(node)
                } else {
                    let id = picture.graph.ids[node];
                    before.get(&id).map(|old| *old as usize)
                }
            };
            fn carried<T: Copy>(
                count: usize,
                old: &[T],
                was: impl Fn(usize) -> Option<usize>,
                new: impl Fn(usize) -> T,
            ) -> Vec<T> {
                (0..count)
                    .map(|node| {
                        was(node)
                            .and_then(|old_node| old.get(old_node).copied())
                            .unwrap_or_else(|| new(node))
                    })
                    .collect()
            }
            self.shown = carried(count, &self.shown, was, |node| places[node]);
            self.light = carried(count, &self.light, was, |_| 1.0);
            self.here = carried(count, &self.here, was, |_| 0.0);
            self.names = carried(count, &self.names, was, |_| 0.0);
            self.sides = carried(count, &self.sides, was, |_| Side::Below);
            // A name may be a new one.
            self.sizes = vec![Vec2::ZERO; count];
            // One file in thirty, and only those that gather others.
            self.major = self
                .ranked
                .get(count / 30)
                .map_or(5, |node| picture.degrees[*node as usize].max(5));
            let now = |node: Option<u32>| {
                let id = *old.graph.ids.get(node? as usize)?;
                let found = picture.graph.ids.iter().position(|other| *other == id)?;
                Some(found as u32)
            };
            self.pointed = now(self.pointed);
            self.current = now(self.current);
            self.drag = self
                .drag
                .as_ref()
                .and_then(|drag| now(Some(drag.node())))
                .map(|node| Drag::new(node, &places, &picture.near));
            self.before_drag = places.clone();
            // A switch waits until the plugin draws what it says.
            let kinds = &picture.source.kinds;
            self.switched
                .retain(|id, on| kinds.iter().any(|kind| kind.id == *id && kind.shown != *on));
            self.found = None;
            self.stale = true;
        }
        self.places = places;
        self.leave_out();
        // The camera follows a new picture, and one that grew off the page,
        // until you take over.
        self.refit = self.fits && (whole || self.page.is_some_and(|page| self.leaves(page)));
    }

    /// Whether the camera leaves out a dot that should show.
    fn leaves(&self, page: Rect) -> bool {
        (0..self.places.len() as u32).any(|node| {
            self.is_visible(node)
                && !page.contains(self.camera.screen(page, self.places[node as usize]))
        })
    }

    /// Show the plugin's `picture`, which `start` starts placing when it's
    /// the first.
    pub(crate) fn follow(&mut self, picture: &Arc<Picture>, start: impl FnOnce() -> GraphWork) {
        let work = self.work.get_or_insert_with(start);
        work.show(picture);
        let now = work.now();
        if now.version != self.version {
            let first = self.version == 0;
            self.version = now.version;
            if first {
                self.fits = true;
            }
            self.take(now.picture, now.places, now.whole);
            if first {
                // It opens on the picture rather than moving to it.
                self.aim = None;
                self.camera = Camera {
                    zoom: 0.0,
                    ..Camera::default()
                };
            }
        }
    }

    /// Work out which dots show, when the picture or the legend changed.
    fn leave_out(&mut self) {
        if std::mem::take(&mut self.stale) || self.visible.len() != self.picture.dots().len() {
            let shown: Vec<bool> = self
                .picture
                .source
                .kinds
                .iter()
                .map(|kind| self.is_on(&kind.id, kind.shown))
                .collect();
            self.visible = self
                .picture
                .dots()
                .iter()
                .map(|dot| shown[dot.kind as usize])
                .collect();
            if self.current.is_some_and(|node| !self.is_visible(node)) {
                self.current = None;
            }
        }
    }

    /// Whether the legend's switch for the kind `id` is on.
    fn is_on(&self, id: &str, shown: bool) -> bool {
        self.switched.get(id).copied().unwrap_or(shown)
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
            if self.camera.zoom == 0.0
                && let Some(aim) = self.aim.take()
            {
                self.camera = aim;
                moved = true;
            }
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
        if self.appeared < 1.0 && !self.picture.dots().is_empty() {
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
        let step = part(9.0);
        for here in &mut self.here {
            if *here < 0.99 {
                *here += (1.0 - *here) * step;
                moving = true;
            } else {
                *here = 1.0;
            }
        }
        self.find();
        let focus = self.focus();
        let wanted = if focus.is_some() || self.found.is_some() {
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
                if let Some((_, found)) = &self.found {
                    lit.clone_from(found);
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
        (1.0 - self.dimmed * (1.0 - self.light[node as usize]) * 0.8) * self.here[node as usize]
    }

    /// The dot that shows its links: the one you pull or point at, or else
    /// the one the keyboard is on.
    fn focus(&self) -> Option<u32> {
        self.drag
            .as_ref()
            .map(Drag::node)
            .or(self.pointed)
            .or(self.current.filter(|_| self.keyed))
    }

    fn draw(&mut self, ui: &mut Ui, page: Rect, seconds: f32) -> bool {
        let ctx = ui.ctx().clone();
        let palette = Palette::of(&ctx);
        let dark = ctx.theme() == egui::Theme::Dark;
        let mut brush = Brush::new(&ctx);
        let picture = self.picture.clone();
        let kinds: Vec<Color32> = picture
            .source
            .kinds
            .iter()
            .map(|kind| kind_color(&ctx, &palette, kind.color))
            .collect();
        let colors: Vec<Color32> = picture
            .dots()
            .iter()
            .map(|dot| kinds[dot.kind as usize])
            .collect();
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
        let focus = self.focus();
        let searching = focus.is_none() && self.found.is_some();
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
            let new = self.here[i].min(self.here[j]);
            let part = base * far * quiet * arrive * new;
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
            if picture.dots()[index].faint {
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
        let label = &self.picture.dots()[index].label;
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

    /// The legend, which also turns each kind on and off. It takes more
    /// rows on a narrow page.
    fn legend(&mut self, ui: &mut Ui, page: Rect, acts: &mut Acts) {
        const DOT: f32 = 8.0;
        let ctx = ui.ctx().clone();
        let palette = Palette::of(&ctx);
        let picture = self.picture.clone();
        let kinds = &picture.source.kinds;
        self.bars[0] = Rect::NOTHING;
        if kinds.len() < 2 {
            return;
        }
        // A kind of rings alone shows one, and a switch with no dots of its
        // own shows a fainter dot.
        let mut looks = vec![(false, false); kinds.len()];
        for dot in picture.dots() {
            let (full, ring) = &mut looks[dot.kind as usize];
            *full |= !dot.faint;
            *ring |= dot.faint;
        }
        let font = theme::font(&ctx, SUPPORTING_SIZE, Weight::Medium);
        let room = (page.width() - (SPACE_16 + SPACE_4) * 2.0).max(SPACE_48);
        let mut width: f32 = 0.0;
        let mut at = Vec2::ZERO;
        let mut items = Vec::new();
        for kind in kinds {
            let most = room - DOT - SPACE_8 * 3.0;
            let galley = crate::plugin_view::line(ui, &kind.label, font.clone(), most);
            let wide = SPACE_8 + DOT + SPACE_8 + galley.size().x + SPACE_8;
            if at.x > 0.0 && at.x + wide > room {
                at = vec2(0.0, at.y + ROW_HEIGHT);
            }
            items.push((at, wide, galley));
            at.x += wide;
            width = width.max(at.x);
        }
        let size = vec2(width, at.y + ROW_HEIGHT) + Vec2::splat(SPACE_4 * 2.0);
        let bar = Rect::from_min_size(
            pos2(page.left() + SPACE_16, page.bottom() - SPACE_16 - size.y),
            size,
        );
        self.bars[0] = bar;
        floating(ui, bar, &palette);
        for ((kind, look), (at, wide, galley)) in kinds.iter().zip(looks).zip(items) {
            let rect =
                Rect::from_min_size(bar.min + Vec2::splat(SPACE_4) + at, vec2(wide, ROW_HEIGHT));
            let id = ui.scope_id().with(("graph-kind", &kind.id));
            let response = ui.interact(rect, id, Sense::click());
            let on = self.is_on(&kind.id, kind.shown);
            response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, &kind.label));
            let painter = ui.painter();
            if response.hovered() {
                painter.rect_filled(
                    rect,
                    theme::control_radius(),
                    palette.foreground.gamma_multiply(0.05),
                );
            }
            if response.has_focus() {
                crate::common::focus_ring(painter, rect, theme::control_radius(), &palette);
            }
            let color = match look {
                (false, false) => palette.muted_foreground.gamma_multiply(0.6),
                _ => kind_color(&ctx, &palette, kind.color),
            };
            let at = pos2(rect.left() + SPACE_8 + DOT / 2.0, rect.center().y);
            if on && look != (false, true) {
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
            let from = pos2(
                at.x + DOT / 2.0 + SPACE_8,
                rect.center().y - galley.size().y / 2.0,
            );
            // A line through it says it's off without its color.
            if !on {
                let middle = rect.center().y + 0.5;
                painter.hline(
                    from.x..=from.x + galley.size().x,
                    middle,
                    egui::Stroke::new(HAIRLINE, text),
                );
            }
            painter.galley_with_override_text_color(from, galley, text);
            if response.clicked() {
                self.switched.insert(kind.id.clone(), !on);
                acts.switched = Some((kind.id.clone(), !on));
                self.stale = true;
            }
        }
    }

    /// Match the dots' names against what you typed, once per word and
    /// picture.
    fn find(&mut self) {
        let query = folded(self.query.trim());
        if query.is_empty() {
            self.found = None;
        } else if self.found.as_ref().is_none_or(|(last, _)| *last != query) {
            let dots = self.picture.dots().iter();
            let found = dots
                .map(|dot| folded(&dot.label).contains(&query))
                .collect();
            self.found = Some((query, found));
        }
    }

    /// The field that lights the dots whose names match. Return or the
    /// down arrow takes the keyboard to the first of them.
    fn search(&mut self, ui: &mut Ui, page: Rect, canvas: Id) {
        const WIDTH: f32 = 208.0;
        let palette = Palette::of(ui.ctx());
        let lang = crate::common::lang(ui.ctx());
        let width = WIDTH.min(page.width() - SPACE_16 * 2.0);
        let bar = Rect::from_min_size(
            pos2(page.right() - SPACE_16 - width, page.top() + SPACE_16),
            vec2(width, ROW_HEIGHT + SPACE_4 * 2.0),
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
        let id = ui.scope_id().with("graph-find");
        // The field would take Return and the arrow, so they're read first.
        let onward = ui.memory(|memory| memory.has_focus(id))
            && ui.input_mut(|input| {
                input.consume_key(egui::Modifiers::NONE, Key::Enter)
                    || input.consume_key(egui::Modifiers::NONE, Key::ArrowDown)
            });
        let edit = egui::TextEdit::singleline(&mut self.query)
            .id(id)
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .hint_text(find)
            .desired_width(field.width());
        let response = ui.put(field, edit);
        response.widget_info(|| WidgetInfo::labeled(Role::SearchInput, true, find));
        if response.has_focus() && ui.input(|input| input.key_pressed(Key::Escape)) {
            self.query.clear();
        }
        self.find();
        if onward && let Some(first) = self.listed(1).first() {
            self.current = Some(*first);
            self.reveal(page);
            ui.memory_mut(|memory| memory.request_focus(canvas));
        }
        if response.changed() {
            ui.ctx().request_repaint();
        }
    }

    /// The dots that show and match what you typed, those with the most
    /// links first, up to `most`.
    fn listed(&self, most: usize) -> Vec<u32> {
        let found = self.found.as_ref().map(|(_, found)| found);
        self.ranked
            .iter()
            .copied()
            .filter(|node| self.is_visible(*node))
            .filter(|node| found.is_none_or(|found| found[*node as usize]))
            .take(most)
            .collect()
    }

    /// Bring the dot the keyboard is on into the page, clear of its edges.
    fn reveal(&mut self, page: Rect) {
        let Some(node) = self.current else { return };
        let [x, y] = self.places[node as usize];
        let camera = self.aim.unwrap_or(self.camera);
        let at = camera.screen(page, [x, y]);
        let room = page.shrink2(vec2(page.width() * 0.12, page.height() * 0.16));
        if !room.contains(at) {
            self.fits = false;
            self.glide = Vec2::ZERO;
            self.aim = Some(Camera {
                center: camera.center + (at - room.clamp(at)) / camera.zoom,
                ..camera
            });
        }
    }

    /// Draw the graph over the rest of `ui`, named `label`, and return what
    /// you did in it.
    pub(crate) fn show(&mut self, ui: &mut Ui, label: &str) -> Acts {
        let mut acts = Acts::default();
        let page = ui.available_rect_before_wrap();
        let seconds = ui.input(|input| input.stable_dt).min(0.05);
        let id: Id = ui.scope_id().with("graph");
        let canvas = ui.interact(page, id, Sense::click_and_drag());
        ui.advance_cursor_after_rect(page);
        if self.page.replace(page).is_none_or(|last| last != page) {
            self.refit |= self.fits;
        }
        self.leave_out();
        let some = !self.picture.dots().is_empty();
        if some {
            self.act(ui, page, &canvas, seconds, &mut acts);
            self.walk(ui, page, &canvas, &mut acts);
        }
        let mut moving = self.navigate(ui, page, &canvas, seconds);
        moving |= self.settle(ui, seconds);
        moving |= self.draw(ui, page, seconds);
        if some {
            self.describe(ui, page, &canvas, label, &mut acts);
            self.legend(ui, page, &mut acts);
            self.search(ui, page, canvas.id);
        }
        if moving || self.stale {
            ui.ctx().request_repaint();
        }
        if let Some((dot, _)) = &acts.open {
            acts.from = self.beside(&dot.id);
        }
        acts
    }

    /// The file a dot's links come from: that of a dot it has a line to.
    fn beside(&self, id: &str) -> Option<String> {
        let dots = self.picture.dots();
        let node = dots.iter().position(|dot| dot.id == id)?;
        let mut near = self.picture.near.of(node as u32).iter();
        near.find_map(|other| {
            let dot = &dots[*other as usize];
            (!dot.faint).then(|| dot.path.clone()).flatten()
        })
    }

    /// Point at, pull and open dots.
    fn act(&mut self, ui: &Ui, page: Rect, canvas: &Response, seconds: f32, acts: &mut Acts) {
        if canvas.is_pointer_button_down_on() {
            self.glide = Vec2::ZERO;
        }
        if canvas.drag_started_by(egui::PointerButton::Primary)
            && let Some(from) = ui.input(|input| input.pointer.press_origin())
            && let Some(node) = self.at(page, from)
        {
            self.take_hold(page, node, from);
        }
        if let Some(moving) = self.pull(page, canvas.interact_pointer_pos(), seconds) {
            if !canvas.dragged() && !moving {
                self.drag = None;
                if let Some(work) = &self.work {
                    let ids = &self.picture.graph.ids;
                    let before = self.before_drag.iter();
                    let moved = ids.iter().zip(self.places.iter()).zip(before);
                    work.keep(
                        moved
                            .filter(|((_, now), before)| now != before)
                            .map(|((id, now), _)| (*id, *now)),
                    );
                }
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
        // Return counts as a click too, which `walk` answers.
        let clicked = canvas.clicked_by(egui::PointerButton::Primary);
        if clicked {
            canvas.request_focus();
            self.current = self.pointed;
        }
        // As a link in a note: Cmd-click, Ctrl-click and a middle click
        // open a tab of its own.
        let kept = canvas.middle_clicked() || ui.input(|input| input.modifiers.command);
        if (clicked || canvas.middle_clicked())
            && let Some(node) = self.pointed
        {
            self.open(node, kept, acts);
        }
    }

    /// Take hold of `node` with the pointer at `from`.
    fn take_hold(&mut self, page: Rect, node: u32, from: Pos2) {
        self.before_drag = self.places.clone();
        self.drag = Some(Drag::new(node, &self.places, &self.picture.near));
        let at = self.places[node as usize];
        self.grab = vec2(at[0], at[1]) - self.camera.plane(page, from);
    }

    /// Bring the dot held, if any, to `pointer`, or leave it where it is
    /// without one. Returns whether the dots that follow still move.
    fn pull(&mut self, page: Rect, pointer: Option<Pos2>, seconds: f32) -> Option<bool> {
        let drag = self.drag.as_mut()?;
        let node = drag.node() as usize;
        let to = pointer.map_or(self.places[node], |pointer| {
            let at = self.camera.plane(page, pointer) + self.grab;
            [at.x, at.y]
        });
        let places = Arc::make_mut(&mut self.places);
        let moving = drag.step(to, seconds, places);
        // The dot stays under the pointer; the rest ease behind it.
        self.shown[node] = places[node];
        Some(moving)
    }

    /// Move the graph `seconds` on by a script rather than by what you do,
    /// as the first-run dialog's clip does: `camera` is the plane's point
    /// in the middle and the zoom, and `hand` where the pointer is and
    /// whether it holds the dot under it. It takes no clicks, keys or
    /// focus, and [`Self::paint`] draws it without its controls.
    pub(crate) fn play(
        &mut self,
        ui: &Ui,
        page: Rect,
        (center, zoom): (Point, f32),
        (pointer, holds): (Pos2, bool),
        seconds: f32,
    ) {
        self.page = Some(page);
        self.leave_out();
        self.camera = Camera {
            center: vec2(center[0], center[1]),
            zoom,
        };
        if holds && self.drag.is_none() {
            if let Some(node) = self.at(page, pointer) {
                self.take_hold(page, node, pointer);
            }
        } else if !holds {
            self.pointed = (self.appeared >= 0.6)
                .then(|| self.at(page, pointer))
                .flatten();
        }
        let moving = self.pull(page, holds.then_some(pointer), seconds);
        if !holds && moving == Some(false) {
            self.drag = None;
        }
        self.settle(ui, seconds);
    }

    /// Draw the graph where [`Self::play`] left it, `seconds` after it was
    /// drawn last.
    pub(crate) fn paint(&mut self, ui: &mut Ui, seconds: f32) {
        if let Some(page) = self.page {
            self.draw(ui, page, seconds);
        }
    }

    fn open(&self, node: u32, kept: bool, acts: &mut Acts) {
        let dot = &self.picture.dots()[node as usize];
        if dot.path.is_some() {
            let how = if kept { OpenAs::Kept } else { OpenAs::Preview };
            acts.open = Some((dot.clone(), how));
        }
    }

    /// Walk the dots with the arrow keys: to a linked dot on that side, or
    /// else the nearest one there. Return opens, plus and minus zoom, zero
    /// shows everything and Escape lets go.
    fn walk(&mut self, ui: &Ui, page: Rect, canvas: &Response, acts: &mut Acts) {
        let focused = canvas.has_focus();
        self.keyed = focused && crate::common::focus_visible(ui.ctx());
        if !focused {
            return;
        }
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                canvas.id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: self.current.is_some(),
                    ..EventFilter::default()
                },
            );
        });
        let pressed = |key| ui.input(|input| input.modifiers.is_none() && input.key_pressed(key));
        for (key, side) in [
            (Key::ArrowLeft, vec2(-1.0, 0.0)),
            (Key::ArrowRight, vec2(1.0, 0.0)),
            (Key::ArrowUp, vec2(0.0, -1.0)),
            (Key::ArrowDown, vec2(0.0, 1.0)),
        ] {
            if pressed(key) {
                self.current = match self.current {
                    Some(from) => self.beyond(from, side).or(Some(from)),
                    None => self.listed(1).first().copied(),
                };
                self.reveal(page);
            }
        }
        if pressed(Key::Escape) {
            self.current = None;
        }
        for (keys, by) in [
            (&[Key::Plus, Key::Equals][..], 1.25),
            (&[Key::Minus][..], 0.8),
        ] {
            if keys.iter().any(|key| pressed(*key)) {
                let camera = self.aim.unwrap_or(self.camera);
                self.fits = false;
                self.aim = Some(Camera {
                    zoom: (camera.zoom * by).clamp(*ZOOM.start(), *ZOOM.end()),
                    ..camera
                });
            }
        }
        if pressed(Key::Num0) {
            self.fits = true;
            self.aim = self.fit(page);
        }
        let (enter, kept) = ui.input(|input| {
            let enter = input.key_pressed(Key::Enter);
            (enter, input.modifiers.command)
        });
        if enter && let Some(node) = self.current {
            self.open(node, kept, acts);
        }
    }

    /// The dot past `from` toward `side`: the nearest linked one, or the
    /// nearest of all when no link leads there.
    fn beyond(&self, from: u32, side: Vec2) -> Option<u32> {
        let [x, y] = self.places[from as usize];
        // How far a dot is, counting what's off to the side as further.
        let far = |node: u32| {
            let [to_x, to_y] = self.places[node as usize];
            let away = vec2(to_x - x, to_y - y);
            let along = away.dot(side);
            (node != from && self.is_visible(node) && along > 0.5 * away.length() && along > 0.0)
                .then(|| 2.0 * away.length() - along)
        };
        let nearest = |nodes: &mut dyn Iterator<Item = u32>| {
            nodes
                .filter_map(|node| Some((far(node)?, node)))
                .min_by(|(a, _), (b, _)| a.total_cmp(b))
                .map(|(_, node)| node)
        };
        nearest(&mut self.picture.near.of(from).iter().copied())
            .or_else(|| nearest(&mut (0..self.places.len() as u32)))
    }

    /// Tell a screen reader what the graph holds: the dot the keyboard is
    /// on, and a list of the dots with what each has lines to. Built only
    /// while something reads it.
    fn describe(
        &mut self,
        ui: &mut Ui,
        page: Rect,
        canvas: &Response,
        label: &str,
        acts: &mut Acts,
    ) {
        let lang = crate::common::lang(ui.ctx());
        let current = self.current.map(|node| {
            let dot = &self.picture.dots()[node as usize];
            format!("{}, {}", dot.label, self.linked_to(node, lang))
        });
        let read = ui.ctx().accesskit_node_builder(canvas.id, |node| {
            node.set_role(Role::Canvas);
            node.set_label(label);
            node.set_live(egui::accesskit::Live::Polite);
            if let Some(current) = current {
                node.set_value(current);
            }
        });
        if read.is_none() {
            return;
        }
        let nodes = self.listed(MOST_LISTED);
        let asked = |id: Id, action| {
            ui.ctx()
                .input(|input| input.has_accesskit_action_request(id, action))
        };
        let list = ui.scope_id().with("graph-files");
        let item = |node: u32| list.with(&self.picture.dots()[node as usize].id);
        let focus = nodes
            .iter()
            .copied()
            .find(|node| asked(item(*node), Action::Focus));
        let open = nodes
            .iter()
            .copied()
            .find(|node| asked(item(*node), Action::Click));
        let builder = UiBuilder::new()
            .scope_id(list)
            .max_rect(page)
            .accessibility_role(Role::List)
            .accessibility_label(lang.pick("Files", "Fichiers", "Archivos"));
        ui.bounded_scope(builder, |ui| {
            for node in &nodes {
                let at = self.camera.screen(page, self.places[*node as usize]);
                let rect = Rect::from_center_size(at, Vec2::splat(self.radius(*node) * 2.0));
                let response = ui.interact(rect.intersect(page), item(*node), Sense::hover());
                let label = &self.picture.dots()[*node as usize].label;
                response.widget_info(|| WidgetInfo::labeled(Role::ListItem, true, label));
                ui.ctx().accesskit_node_builder(response.id, |builder| {
                    builder.set_description(self.linked_to(*node, lang));
                    builder.add_action(Action::Click);
                    builder.add_action(Action::Focus);
                });
            }
        });
        if let Some(node) = focus {
            self.current = Some(node);
            self.reveal(page);
            canvas.request_focus();
        }
        if let Some(node) = open {
            self.open(node, false, acts);
        }
    }

    /// What the dot `node` has lines to, in words.
    fn linked_to(&self, node: u32, lang: Lang) -> String {
        const MOST: usize = 12;
        let near: Vec<u32> = {
            let near = self.picture.near.of(node).iter().copied();
            near.filter(|other| self.is_visible(*other)).collect()
        };
        if near.is_empty() {
            return lang
                .pick("no links", "aucun lien", "sin enlaces")
                .to_owned();
        }
        let names: Vec<&str> = near
            .iter()
            .take(MOST)
            .map(|other| self.picture.dots()[*other as usize].label.as_str())
            .collect();
        let names = names.join(", ");
        let more = near.len().saturating_sub(MOST);
        match (lang, more) {
            (Lang::En, 0) => format!("linked with {names}"),
            (Lang::Fr, 0) => format!("lié à {names}"),
            (Lang::Es, 0) => format!("enlazado con {names}"),
            (Lang::En, more) => format!("linked with {names} and {more} more"),
            (Lang::Fr, more) => format!("lié à {names} et {more} de plus"),
            (Lang::Es, more) => format!("enlazado con {names} y {more} más"),
        }
    }
}

/// The graphs open in tabs.
#[derive(Default)]
pub(crate) struct Graphs {
    tabs: HashMap<app_core::TabId, GraphView>,
}

impl Graphs {
    /// Forget the graphs of the tabs that closed or show something else.
    pub(crate) fn retain(&mut self, app: &app_core::App) {
        self.tabs.retain(|tab, _| {
            app.tabs().iter().chain(app.side_tabs()).any(|open| {
                open.id() == *tab && !matches!(open.content(), app_core::TabContent::File { .. })
            })
        });
    }

    pub(crate) fn of(&mut self, tab: app_core::TabId) -> &mut GraphView {
        self.tabs.entry(tab).or_default()
    }

    /// Forget the graph in `tab`, as when its page shows none.
    pub(crate) fn forget(&mut self, tab: app_core::TabId) {
        self.tabs.remove(&tab);
    }
}

impl crate::NouraUi {
    /// Where the dot named `name` is on screen in the graph drawn last,
    /// for tests.
    #[doc(hidden)]
    pub fn graph_dot(&self, name: &str) -> Option<Pos2> {
        self.graphs.tabs.values().find_map(|view| {
            let node = view
                .picture
                .dots()
                .iter()
                .position(|dot| dot.label == name)?;
            view.is_visible(node as u32)
                .then_some(view.camera.screen(view.page?, view.shown[node]))
        })
    }

    /// The names of the dots that show in the graph drawn last, and where
    /// each goes on the graph's own plane, for tests.
    #[doc(hidden)]
    pub fn graph_dots(&self) -> Vec<(String, Point)> {
        let views = self.graphs.tabs.values();
        views
            .flat_map(|view| {
                let dots = view.picture.dots().iter().zip(view.places.iter());
                dots.zip(&view.visible)
                    .filter(|(_, visible)| **visible)
                    .map(|((dot, at), _)| (dot.label.clone(), *at))
            })
            .collect()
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
        self.0.show(ui, "");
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
