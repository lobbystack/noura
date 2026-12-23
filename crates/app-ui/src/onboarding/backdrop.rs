//! The quiet picture of the app behind the onboarding dialog: the title
//! bar row, the rail, the sidebar and a note, blurred.
//!
//! egui has no blur, so this draws the picture once on the CPU at a third
//! of a pixel a point, blurs those few pixels, and keeps them as one
//! texture that every renderer stretches back with its ordinary linear
//! filter. A frame then costs one textured rectangle. The picture is drawn
//! again only when the window's size or the appearance changes. It holds no
//! widget, so neither the keyboard nor a screen reader meets it.

use egui::{Color32, ColorImage, Context, Id, Painter, Rect, TextureHandle, TextureOptions, pos2};
use resvg::{tiny_skia, usvg};

use crate::{
    common::mix,
    icons,
    theme::{Palette, RAIL_WIDTH, TITLE_BAR_HEIGHT},
};

/// The picture's pixels for each point of the window.
const DENSITY: f32 = 0.34;

/// How far the blur spreads, in points: enough that no line of text can be
/// read, while the rail, the sidebar and the note keep their shapes.
const SPREAD: f32 = 7.0;

/// The sidebar's width in the picture.
const SIDEBAR: f32 = 224.0;

/// The widest the note's text runs.
const NOTE: f32 = 680.0;

#[derive(Clone)]
struct Picture {
    size: [u32; 2],
    dark: bool,
    texture: Option<TextureHandle>,
}

/// Paint the picture over `rect`, the whole window, or the plain page color
/// when it can't be drawn.
pub(super) fn paint(painter: &Painter, rect: Rect, dark: bool) {
    let ctx = painter.ctx();
    let palette = Palette::of(ctx);
    painter.rect_filled(rect, 0.0, palette.background);
    if let Some(texture) = texture(ctx, rect, dark, &palette) {
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(texture.id(), rect, whole, Color32::WHITE);
    }
    let dim = Color32::from_black_alpha(if dark { 92 } else { 26 });
    painter.rect_filled(rect, 0.0, dim);
}

fn texture(ctx: &Context, rect: Rect, dark: bool, palette: &Palette) -> Option<TextureHandle> {
    let size = [rect.width().round() as u32, rect.height().round() as u32];
    let id = Id::unique(("onboarding-backdrop", ctx.viewport_id()));
    let kept: Option<Picture> = ctx.data(|data| data.get_temp(id));
    if let Some(kept) = kept
        && kept.size == size
        && kept.dark == dark
    {
        return kept.texture;
    }
    let texture = draw(size, palette)
        .map(|image| ctx.load_texture("onboarding-backdrop", image, TextureOptions::LINEAR));
    let picture = Picture {
        size,
        dark,
        texture: texture.clone(),
    };
    ctx.data_mut(|data| data.insert_temp(id, picture));
    texture
}

/// The picture of a window `size` points large, blurred.
fn draw(size: [u32; 2], palette: &Palette) -> Option<ColorImage> {
    let width = ((size[0] as f32 * DENSITY).ceil() as u32).max(1);
    let height = ((size[1] as f32 * DENSITY).ceil() as u32).max(1);
    let svg = shell(size[0] as f32, size[1] as f32, palette);
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(DENSITY, DENSITY),
        &mut pixmap.as_mut(),
    );
    let size = [width as usize, height as usize];
    let mut pixels: Vec<[f32; 3]> = pixmap
        .pixels()
        .iter()
        .map(|pixel| [pixel.red(), pixel.green(), pixel.blue()].map(f32::from))
        .collect();
    blur(&mut pixels, size, SPREAD * DENSITY);
    let pixels = pixels
        .into_iter()
        .map(|pixel| {
            let [red, green, blue] = pixel.map(|channel| channel.round() as u8);
            Color32::from_rgb(red, green, blue)
        })
        .collect();
    Some(ColorImage::new(size, pixels))
}

/// Blur `pixels`, `width` by `height`, with a Gaussian of `sigma` pixels,
/// one direction at a time. Pixels past an edge repeat the edge's.
fn blur(pixels: &mut Vec<[f32; 3]>, [width, height]: [usize; 2], sigma: f32) {
    let reach = (sigma * 3.0).ceil() as isize;
    let mut kernel: Vec<f32> = (-reach..=reach)
        .map(|at| (-(at * at) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|weight| *weight /= total);
    for (step, length, line, lines) in [(1, width, width, height), (width, height, 1, width)] {
        let mut out = vec![[0.0; 3]; pixels.len()];
        for across in 0..lines {
            let start = across * line;
            for along in 0..length {
                let sum = &mut out[start + along * step];
                for (weight, offset) in kernel.iter().zip(-reach..=reach) {
                    let from = (along as isize + offset).clamp(0, length as isize - 1) as usize;
                    let pixel = pixels[start + from * step];
                    for channel in 0..3 {
                        sum[channel] += weight * pixel[channel];
                    }
                }
            }
        }
        *pixels = out;
    }
}

/// An SVG of the app in a window `width` by `height` points.
fn shell(width: f32, height: f32, palette: &Palette) -> String {
    let mut svg = Svg::new(width, height);
    // Softer than the app's own text, so nothing behind the dialog draws
    // the eye.
    let ink = mix(palette.background, palette.foreground, 0.5);
    let quiet = mix(palette.background, palette.muted_foreground, 0.7);
    let side = RAIL_WIDTH + SIDEBAR;
    let page = palette.background;
    // Both run past the window's end, where the picture's last pixels are.
    let past = 2.0 / DENSITY;
    svg.rect(0.0, 0.0, width + past, height + past, 0.0, palette.sidebar);
    svg.rect(
        side,
        TITLE_BAR_HEIGHT,
        width - side + past,
        height,
        0.0,
        page,
    );
    // The open tab, joined to the page.
    svg.rect(side + 74.0, 10.0, 168.0, 40.0, 8.0, page);
    svg.words(side + 88.0, 22.0, 9.0, &[96.0], ink);
    svg.rect(
        0.0,
        TITLE_BAR_HEIGHT,
        side,
        1.0,
        0.0,
        palette.sidebar_border,
    );
    svg.rect(
        RAIL_WIDTH,
        TITLE_BAR_HEIGHT,
        1.0,
        height,
        0.0,
        palette.sidebar_border,
    );
    svg.rect(
        side,
        TITLE_BAR_HEIGHT,
        1.0,
        height,
        0.0,
        palette.sidebar_border,
    );

    // The rail, with Files open.
    svg.rect(
        8.0,
        44.0,
        32.0,
        32.0,
        8.0,
        mix(palette.sidebar_accent, ink, 0.06),
    );
    for (index, icon) in [icons::FILES, icons::TASKS, icons::CALENDAR, icons::PROJECTS]
        .into_iter()
        .enumerate()
    {
        let color = if index == 0 { ink } else { quiet };
        svg.icon(icon, 14.0, 50.0 + 36.0 * index as f32, color, index == 0);
    }
    svg.icon(icons::SETTINGS, 14.0, height - 34.0, quiet, false);

    // The sidebar: search, then the files.
    let left = RAIL_WIDTH + 12.0;
    svg.rect(left, 44.0, SIDEBAR - 24.0, 28.0, 8.0, palette.control);
    svg.words(left + 30.0, 58.0, 8.0, &[44.0], quiet);
    svg.words(left + 24.0, 96.0, 7.0, &[28.0], quiet);
    let rows: [(f32, &[f32], bool); 11] = [
        (0.0, &[46.0], true),
        (12.0, &[34.0, 40.0], false),
        (12.0, &[30.0, 62.0], false),
        (12.0, &[52.0, 48.0], false),
        (0.0, &[50.0], true),
        (12.0, &[72.0], false),
        (12.0, &[68.0], false),
        (0.0, &[56.0], true),
        (0.0, &[48.0], true),
        (0.0, &[36.0], false),
        (0.0, &[52.0, 34.0], false),
    ];
    for (index, (indent, words, folder)) in rows.into_iter().enumerate() {
        let middle = 128.0 + 28.0 * index as f32;
        if index == 3 {
            svg.rect(
                left + 4.0,
                middle - 13.0,
                SIDEBAR - 32.0,
                26.0,
                6.0,
                palette.sidebar_accent,
            );
        }
        let icon = if folder { icons::FOLDER } else { icons::NOTE };
        svg.icon_sized(icon, left + 12.0 + indent, middle - 8.0, 16.0, quiet, false);
        svg.words(left + 36.0 + indent, middle, 8.0, words, ink);
    }

    // The note, centered in what's left.
    let room = width - side;
    let column = (room - 96.0).clamp(0.0, NOTE);
    let x = side + (room - column) / 2.0;
    let fits = |words: &'static [f32]| {
        let mut used = 0.0;
        words
            .iter()
            .take_while(move |word| {
                used += **word + 6.0;
                used <= column
            })
            .copied()
            .collect::<Vec<_>>()
    };
    svg.words(x, 110.0, 20.0, &fits(&[118.0, 104.0]), ink);
    let paragraph: [&'static [f32]; 3] = [
        &[
            24.0, 30.0, 28.0, 36.0, 30.0, 32.0, 24.0, 48.0, 72.0, 28.0, 34.0, 44.0, 24.0, 40.0,
        ],
        &[
            62.0, 26.0, 32.0, 20.0, 58.0, 16.0, 68.0, 48.0, 18.0, 52.0, 52.0, 24.0, 40.0,
        ],
        &[54.0, 20.0, 34.0],
    ];
    for (index, line) in paragraph.into_iter().enumerate() {
        svg.words(x, 158.0 + 23.0 * index as f32, 9.0, &fits(line), ink);
    }
    let lists: [(&'static [f32], [&'static [f32]; 4]); 3] = [
        (
            &[56.0],
            [
                &[26.0, 22.0, 38.0, 32.0, 18.0, 26.0, 34.0, 36.0, 26.0, 42.0],
                &[32.0, 14.0, 40.0, 10.0, 50.0, 18.0, 10.0, 42.0],
                &[36.0, 22.0, 50.0, 22.0, 22.0, 22.0, 30.0, 48.0, 54.0],
                &[30.0, 40.0, 60.0, 40.0, 28.0],
            ],
        ),
        (
            &[84.0],
            [
                &[52.0, 34.0, 26.0, 52.0, 18.0, 70.0],
                &[44.0, 46.0, 30.0, 22.0, 42.0],
                &[36.0, 30.0, 10.0, 34.0, 16.0, 36.0, 44.0],
                &[48.0, 60.0, 24.0],
            ],
        ),
        (
            &[44.0, 78.0],
            [
                &[32.0, 34.0, 22.0, 80.0, 50.0],
                &[18.0, 20.0, 34.0, 22.0, 46.0, 58.0],
                &[42.0, 60.0, 10.0, 26.0],
                &[30.0, 52.0, 40.0],
            ],
        ),
    ];
    let mut y = 262.0;
    for (title, items) in lists {
        svg.words(x, y, 14.0, &fits(title), ink);
        for item in items {
            y += 28.0;
            svg.rect(x + 10.0, y + 11.0, 5.0, 5.0, 2.5, quiet);
            svg.words(x + 26.0, y + 14.0, 9.0, &fits(item), ink);
        }
        y += 68.0;
    }
    svg.end()
}

struct Svg(String);

impl Svg {
    fn new(width: f32, height: f32) -> Self {
        Self(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">"#
        ))
    }

    fn rect(&mut self, x: f32, y: f32, width: f32, height: f32, radius: f32, color: Color32) {
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let (fill, opacity) = css(color);
        self.0.push_str(&format!(
            r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="{radius}" fill="{fill}" fill-opacity="{opacity}"/>"#
        ));
    }

    /// A line of words `widths` wide, centered on `middle`.
    fn words(&mut self, x: f32, middle: f32, height: f32, widths: &[f32], color: Color32) {
        let mut left = x;
        for width in widths {
            // Letters cover about half of their line.
            self.rect(
                left,
                middle - height / 2.0,
                *width,
                height,
                2.0,
                color.gamma_multiply(0.62),
            );
            left += width + 6.0;
        }
    }

    fn icon(&mut self, icon: icons::Icon, x: f32, y: f32, color: Color32, filled: bool) {
        self.icon_sized(icon, x, y, 20.0, color, filled);
    }

    fn icon_sized(
        &mut self,
        icon: icons::Icon,
        x: f32,
        y: f32,
        side: f32,
        color: Color32,
        filled: bool,
    ) {
        let (color, _) = css(color);
        let paint = if filled {
            format!(r#"fill="{color}""#)
        } else {
            format!(r#"fill="none" stroke="{color}" stroke-width="1.65""#)
        };
        let scale = side / 24.0;
        self.0.push_str(&format!(
            r#"<g transform="translate({x} {y}) scale({scale})" {paint}>{}</g>"#,
            icon.elements(filled)
        ));
    }

    fn end(mut self) -> String {
        self.0.push_str("</svg>");
        self.0
    }
}

/// `color` as an SVG color and its opacity.
fn css(color: Color32) -> (String, f32) {
    let [red, green, blue, alpha] = color.to_srgba_unmultiplied();
    (
        format!("#{red:02x}{green:02x}{blue:02x}"),
        f32::from(alpha) / 255.0,
    )
}
