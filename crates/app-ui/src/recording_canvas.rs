//! Draws the recording pill into a bitmap, without a window or a GPU, so
//! each system can put it in the small window it shows above other apps.
//! It keeps an egui context of its own: Noura's windows may be closed.

use std::collections::HashMap;

use egui::epaint::{ImageData, Primitive, Vertex};
use egui::{ClippedPrimitive, Color32, Context, Pos2, RawInput, Rect, TextureId, Theme};

use crate::recording_pill::{Look, RecordingPill, WINDOW};

/// Premultiplied RGBA pixels, from the top left.
pub struct Bitmap {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// The pill and what it draws with, for one window.
pub struct RecordingCanvas {
    ctx: Context,
    raster: Raster,
    pill: RecordingPill,
    bitmap: Bitmap,
    scale: f32,
    now: f64,
}

impl RecordingCanvas {
    /// `still` asks for less motion. `scale` is pixels per point.
    pub fn new(theme: Theme, still: bool, scale: f32) -> Self {
        let ctx = Context::default();
        crate::theme::install(&ctx);
        ctx.options_mut(|options| options.theme_preference = theme.into());
        if still {
            ctx.all_styles_mut(|style| style.animation_time = 0.0);
        }
        let mut canvas = Self {
            ctx,
            raster: Raster::default(),
            pill: RecordingPill::default(),
            bitmap: Bitmap {
                width: 0,
                height: 0,
                rgba: Vec::new(),
            },
            scale: 0.0,
            now: 0.0,
        };
        canvas.set_scale(scale);
        canvas
    }

    /// Draw for a screen of `scale` pixels per point from now on.
    pub fn set_scale(&mut self, scale: f32) {
        let scale = scale.clamp(0.5, 8.0);
        if scale == self.scale {
            return;
        }
        self.scale = scale;
        let [width, height] = [WINDOW.x, WINDOW.y].map(|side| (side * scale).round() as usize);
        self.bitmap = Bitmap {
            width,
            height,
            rgba: vec![0; width * height * 4],
        };
    }

    /// Draw the frame `dt` seconds after the last. Returns whether the
    /// pill still shows.
    pub fn frame(&mut self, look: &Look<'_>, dt: f32) -> bool {
        self.now += f64::from(dt);
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, WINDOW)),
            time: Some(self.now),
            ..RawInput::default()
        };
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.scale);
        let mut shows = false;
        let pill = &mut self.pill;
        let mut output = self
            .ctx
            .clone()
            .run_ui(input, |ui| shows = pill.show(ui, look, dt));
        self.raster.update(&output.textures_delta);
        output.textures_delta.clear();
        let shapes = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        self.raster
            .paint(&mut self.bitmap, &shapes, output.pixels_per_point);
        shows
    }

    pub fn bitmap(&self) -> &Bitmap {
        &self.bitmap
    }
}

/// Paints egui's triangles as its GPU shaders blend them: premultiplied,
/// in gamma space.
#[derive(Default)]
struct Raster {
    textures: HashMap<TextureId, Texture>,
}

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
}

impl Texture {
    /// The color at `u`, `v`, blended from the four pixels around it.
    fn at(&self, u: f32, v: f32) -> [f32; 4] {
        let [width, height] = self.size;
        let (x, y) = (u * width as f32 - 0.5, v * height as f32 - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let (right_share, bottom_share) = (x - left, y - top);
        let pixel = |x: f32, y: f32| {
            let x = x.clamp(0.0, width as f32 - 1.0) as usize;
            let y = y.clamp(0.0, height as f32 - 1.0) as usize;
            self.pixels[y * width + x].to_array().map(f32::from)
        };
        let (a, b) = (pixel(left, top), pixel(left + 1.0, top));
        let (c, d) = (pixel(left, top + 1.0), pixel(left + 1.0, top + 1.0));
        std::array::from_fn(|i| {
            let above = a[i] * (1.0 - right_share) + b[i] * right_share;
            let below = c[i] * (1.0 - right_share) + d[i] * right_share;
            (above * (1.0 - bottom_share) + below * bottom_share) / 255.0
        })
    }
}

/// Fractions of a pixel a corner sits at, so triangles that share an edge
/// neither overlap nor leave a gap.
const SUB: i64 = 256;

impl Raster {
    fn update(&mut self, delta: &egui::TexturesDelta) {
        for (id, change) in delta
            .set
            .iter()
            .flat_map(|(id, changes)| changes.iter().map(move |change| (id, change)))
        {
            let ImageData::Color(image) = &change.image;
            let Some([x, y]) = change.pos else {
                self.textures.insert(
                    *id,
                    Texture {
                        size: image.size,
                        pixels: image.pixels.clone(),
                    },
                );
                continue;
            };
            if let Some(texture) = self.textures.get_mut(id) {
                let wide = image.size[0];
                for (row, pixels) in image.pixels.chunks_exact(wide).enumerate() {
                    let to = (y + row) * texture.size[0] + x;
                    texture.pixels[to..to + wide].copy_from_slice(pixels);
                }
            }
        }
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    fn paint(&self, out: &mut Bitmap, shapes: &[ClippedPrimitive], scale: f32) {
        out.rgba.fill(0);
        for ClippedPrimitive {
            clip_rect,
            primitive,
        } in shapes
        {
            let Primitive::Mesh(mesh) = primitive else {
                continue;
            };
            let Some(texture) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let pixel =
                |at: f32, most: usize| ((at * scale).round().max(0.0) as i32).min(most as i32);
            let clip = [
                pixel(clip_rect.min.x, out.width),
                pixel(clip_rect.min.y, out.height),
                pixel(clip_rect.max.x, out.width),
                pixel(clip_rect.max.y, out.height),
            ];
            for corners in mesh.indices.as_chunks::<3>().0 {
                let corner = |index: usize| &mesh.vertices[corners[index] as usize];
                triangle(out, clip, scale, [corner(0), corner(1), corner(2)], texture);
            }
        }
    }
}

fn triangle(
    out: &mut Bitmap,
    clip: [i32; 4],
    scale: f32,
    mut corners: [&Vertex; 3],
    texture: &Texture,
) {
    if corners
        .iter()
        .all(|corner| corner.color == Color32::TRANSPARENT)
    {
        return;
    }
    let fixed = |at: f32| (at * scale * SUB as f32).round() as i64;
    let mut at = corners.map(|corner| [fixed(corner.pos.x), fixed(corner.pos.y)]);
    let mut area = (at[1][0] - at[0][0]) * (at[2][1] - at[0][1])
        - (at[1][1] - at[0][1]) * (at[2][0] - at[0][0]);
    if area == 0 {
        return;
    }
    if area < 0 {
        corners.swap(1, 2);
        at.swap(1, 2);
        area = -area;
    }
    let least = |axis: usize| (at.iter().map(|p| p[axis]).min().unwrap_or(0) / SUB) as i32;
    let most = |axis: usize| (at.iter().map(|p| p[axis]).max().unwrap_or(0) / SUB) as i32 + 1;
    let (x0, x1) = (least(0).max(clip[0]), most(0).min(clip[2]));
    let (y0, y1) = (least(1).max(clip[1]), most(1).min(clip[3]));

    // Each edge's direction, start, and whether it owns the pixels on it:
    // top and left edges do, so neighbors never both paint one.
    let edge = |from: [i64; 2], to: [i64; 2]| {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let owns = dy < 0 || (dy == 0 && dx > 0);
        (dx, dy, from, if owns { 0 } else { -1 })
    };
    let edges = [edge(at[1], at[2]), edge(at[2], at[0]), edge(at[0], at[1])];
    let colors = corners.map(|corner| corner.color.to_array().map(f32::from));
    let uv = corners.map(|corner| corner.uv);
    // Most shapes take one white pixel of the texture.
    let solid = (uv[0] == uv[1] && uv[1] == uv[2]).then(|| texture.at(uv[0].x, uv[0].y));
    for y in y0..y1 {
        for x in x0..x1 {
            let middle = [i64::from(x) * SUB + SUB / 2, i64::from(y) * SUB + SUB / 2];
            let inside: [i64; 3] = std::array::from_fn(|i| {
                let (dx, dy, from, _) = edges[i];
                dx * (middle[1] - from[1]) - dy * (middle[0] - from[0])
            });
            if (0..3).any(|i| inside[i] + edges[i].3 < 0) {
                continue;
            }
            let share = inside.map(|inside| inside as f32 / area as f32);
            let blend = |values: [f32; 3]| {
                share[0] * values[0] + share[1] * values[1] + share[2] * values[2]
            };
            let texel = solid
                .unwrap_or_else(|| texture.at(blend(uv.map(|uv| uv.x)), blend(uv.map(|uv| uv.y))));
            let source: [f32; 4] =
                std::array::from_fn(|i| blend(colors.map(|color| color[i])) * texel[i]);
            let start = (y as usize * out.width + x as usize) * 4;
            let keep = 1.0 - source[3] / 255.0;
            for (under, over) in out.rgba[start..start + 4].iter_mut().zip(source) {
                *under = (over + f32::from(*under) * keep + 0.5).min(255.0) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording_pill::{Edge, Phase};

    fn look(phase: Phase<'_>, edge: Edge) -> Look<'_> {
        Look {
            phase,
            hands_free: None,
            next: false,
            label: None,
            edge,
        }
    }

    fn run(canvas: &mut RecordingCanvas, look: &Look<'_>, frames: usize) -> bool {
        (0..frames).fold(false, |_, _| canvas.frame(look, 1.0 / 60.0))
    }

    /// The first and last row and column with something in them, as shares
    /// of the window.
    fn extent(bitmap: &Bitmap, alpha: u8) -> [f32; 4] {
        let mut all = [1.0f32, 1.0, 0.0, 0.0];
        for (index, pixel) in bitmap.rgba.as_chunks::<4>().0.iter().enumerate() {
            if pixel[3] >= alpha {
                let x = (index % bitmap.width) as f32 / bitmap.width as f32;
                let y = (index / bitmap.width) as f32 / bitmap.height as f32;
                all = [all[0].min(x), all[1].min(y), all[2].max(x), all[3].max(y)];
            }
        }
        all
    }

    #[test]
    fn every_look_stays_inside_the_window_at_every_scale() {
        for scale in [1.0, 1.25, 2.0] {
            for edge in [Edge::Top, Edge::Bottom] {
                let mut canvas = RecordingCanvas::new(Theme::Dark, false, scale);
                for phase in [
                    Phase::Starting,
                    Phase::Listening { level: 1.0 },
                    Phase::Transcribing,
                    Phase::Message {
                        text: "Transcription impossible",
                        problem: true,
                    },
                    Phase::Message {
                        text: "Téléchargez un modèle vocal",
                        problem: true,
                    },
                ] {
                    // A second, in few frames: drawing one is slow in a test.
                    assert!((0..10).fold(false, |_, _| canvas.frame(&look(phase, edge), 0.1)));
                    let bitmap = canvas.bitmap();
                    assert_eq!(bitmap.width, (WINDOW.x * scale).round() as usize);
                    // The pill itself is opaque; its shadow fades out
                    // before the window ends.
                    let [left, top, right, bottom] = extent(bitmap, 250);
                    assert!(left > 0.05 && right < 0.95, "{phase:?} at {scale}");
                    assert!(top > 0.05 && bottom < 0.95, "{phase:?} at {scale}");
                    for (index, pixel) in bitmap.rgba.as_chunks::<4>().0.iter().enumerate() {
                        // Premultiplied: no color is brighter than its alpha.
                        assert!(pixel[..3].iter().all(|c| *c <= pixel[3]));
                        let row = index / bitmap.width;
                        let column = index % bitmap.width;
                        if row == 0
                            || column == 0
                            || row == bitmap.height - 1
                            || column == bitmap.width - 1
                        {
                            assert!(pixel[3] <= 3, "{phase:?}'s shadow is cut off");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_replay_draws_the_pill_as_it_was_at_that_moment() {
        let at = |time: f32| {
            let phase = if time < 0.5 {
                Phase::Listening { level: 0.7 }
            } else {
                Phase::Transcribing
            };
            look(phase, Edge::Top)
        };
        let ctx = Context::default();
        crate::theme::install(&ctx);
        let draw = |add: &mut dyn FnMut(&egui::Ui)| {
            let mut output = ctx.run_ui(RawInput::default(), |ui| add(ui));
            output.textures_delta.clear();
            format!("{:?}", output.shapes)
        };
        let mut live = RecordingPill::default();
        let mut last = String::new();
        for frame in 1..=48 {
            last = draw(&mut |ui| {
                live.show(ui, &at(frame as f32 / 60.0), 1.0 / 60.0);
            });
        }
        let replayed = draw(&mut |ui| {
            RecordingPill::replay(ui.painter(), ui.max_rect(), 0.8, at);
        });
        assert!(last.contains("Mesh"));
        assert!(last == replayed, "the replay drew another pill");
    }

    #[test]
    fn it_leaves_and_draws_nothing_once_it_has() {
        for still in [false, true] {
            let mut canvas = RecordingCanvas::new(Theme::Light, still, 2.0);
            run(
                &mut canvas,
                &look(Phase::Listening { level: 0.5 }, Edge::Top),
                30,
            );
            assert!(!run(&mut canvas, &look(Phase::Gone, Edge::Top), 60));
            assert!(canvas.bitmap().rgba.iter().all(|value| *value == 0));
        }
    }

    #[test]
    fn with_less_motion_the_ribbon_keeps_its_shape() {
        let alphas = |still: bool| {
            let mut canvas = RecordingCanvas::new(Theme::Dark, still, 1.0);
            let shows = look(Phase::Listening { level: 0.6 }, Edge::Top);
            run(&mut canvas, &shows, 90);
            let before = canvas.bitmap().rgba.clone();
            run(&mut canvas, &shows, 20);
            before == canvas.bitmap().rgba
        };
        assert!(alphas(true), "it moves");
        assert!(!alphas(false), "it should move");
    }
}
