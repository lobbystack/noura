//! Color emoji in notes. Apple's own are in a format only its text engine
//! draws, so Core Text draws each one the editor shapes, and Noura ships no
//! emoji font for them.

use std::{
    collections::HashMap,
    ptr::NonNull,
    sync::{Mutex, PoisonError},
};

use editor_egui::SystemGlyphs;
use glyphon::fontdb::{Database, ID};
use objc2_core_foundation::{CFRetained, CFString, CGFloat, CGPoint, CGRect};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_core_text::{CTFont, CTFontOrientation};

const FAMILY: &str = "Apple Color Emoji";
/// The same font under its PostScript name.
const NAME: &str = "AppleColorEmoji";
/// The size glyphs are measured at.
const MEASURED: CGFloat = 100.0;

/// The system's emoji font in `fonts`, if it's there.
pub(crate) fn face(fonts: &Database) -> Option<ID> {
    fonts
        .faces()
        .find(|face| face.families.iter().any(|(name, _)| name == FAMILY))
        .map(|face| face.id)
}

pub(crate) struct Emoji {
    font: ID,
    measured: Mutex<HashMap<u16, Option<[f32; 4]>>>,
}

impl Emoji {
    pub(crate) fn new(fonts: &Database) -> Option<Self> {
        Some(Self {
            font: face(fonts)?,
            measured: Mutex::default(),
        })
    }
}

fn font(size: CGFloat) -> CFRetained<CTFont> {
    // SAFETY: a null matrix is the identity.
    unsafe { CTFont::with_name(&CFString::from_static_str(NAME), size, std::ptr::null()) }
}

fn bounds(font: &CTFont, glyph: u16) -> Option<CGRect> {
    // SAFETY: `glyph` is one glyph and lives through the call, and a null
    // array of boxes asks for the box around it alone.
    let bounds = unsafe {
        font.bounding_rects_for_glyphs(
            CTFontOrientation::Horizontal,
            NonNull::from(&glyph),
            std::ptr::null_mut(),
            1,
        )
    };
    (bounds.size.width > 0.0 && bounds.size.height > 0.0).then_some(bounds)
}

impl SystemGlyphs for Emoji {
    fn font(&self) -> ID {
        self.font
    }

    fn bounds(&self, glyph: u16) -> Option<[f32; 4]> {
        let mut measured = self.measured.lock().unwrap_or_else(PoisonError::into_inner);
        *measured.entry(glyph).or_insert_with(|| {
            let bounds = bounds(&font(MEASURED), glyph)?;
            let part = |length: CGFloat| (length / MEASURED) as f32;
            Some([
                part(bounds.origin.x),
                -part(bounds.origin.y + bounds.size.height),
                part(bounds.size.width),
                part(bounds.size.height),
            ])
        })
    }

    fn draw(&self, glyph: u16, width: u16, height: u16) -> Vec<u8> {
        let mut pixels = vec![0; usize::from(width) * usize::from(height) * 4];
        draw_into(&mut pixels, glyph, width, height);
        pixels
    }
}

/// Draws `glyph` over all of `pixels`, `width` by `height` in RGBA. They
/// stay clear when the system can't draw it.
fn draw_into(pixels: &mut [u8], glyph: u16, width: u16, height: u16) -> Option<()> {
    let measured = bounds(&font(MEASURED), glyph)?;
    let across = CGFloat::from(width) / measured.size.width;
    let up = CGFloat::from(height) / measured.size.height;
    // The emoji come in a few sizes, so the font's own size picks the one
    // that fits.
    let font = font(MEASURED * across.min(up));
    let bounds = bounds(&font, glyph)?;
    // SAFETY: Core Graphics exports the name for as long as the app runs.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // SAFETY: `pixels` holds `height` rows of `width` pixels of four bytes
    // and outlives the context, which goes at the end of this function.
    let context = unsafe {
        CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            usize::from(width),
            usize::from(height),
            8,
            usize::from(width) * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    CGContext::scale_ctm(
        Some(&context),
        CGFloat::from(width) / bounds.size.width,
        CGFloat::from(height) / bounds.size.height,
    );
    let at = CGPoint::new(-bounds.origin.x, -bounds.origin.y);
    // SAFETY: both point to one value that lives through the call.
    unsafe { font.draw_glyphs(NonNull::from(&glyph), NonNull::from(&at), 1, &context) };
    drop(context);
    // The editor's colors aren't multiplied by their opacity.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for color in &mut pixel[..3] {
                *color = u8::try_from((u16::from(*color) * 255 / alpha).min(255)).unwrap_or(255);
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many pixels of `glyph` show, and how many of them have a color
    /// other than gray.
    fn drawn(emoji: &Emoji, glyph: u16) -> (usize, usize) {
        let [_, _, width, height] = emoji.bounds(glyph).expect("the glyph has a box");
        let (width, height) = ((width * 40.0) as u16, (height * 40.0) as u16);
        let pixels = emoji.draw(glyph, width, height);
        assert_eq!(pixels.len(), usize::from(width) * usize::from(height) * 4);
        let shown = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] > 0);
        let colored = shown
            .clone()
            .filter(|pixel| pixel[0].abs_diff(pixel[1]) > 24 || pixel[1].abs_diff(pixel[2]) > 24);
        (shown.count(), colored.count())
    }

    #[test]
    fn each_emoji_is_one_picture_in_color() {
        let fonts = crate::fonts::database();
        let emoji = Emoji::new(&fonts).expect("the system has its emoji font");
        for text in ["🎉", "✅", "🚀", "👍🏽", "🇨🇦", "👨‍👩‍👧", "1️⃣"]
        {
            let glyphs = crate::fonts::glyphs_of(text);
            assert_eq!(glyphs.len(), 1, "{text} is one picture: {glyphs:?}");
            let (font, glyph) = glyphs[0];
            assert_eq!(font, emoji.font(), "{text}");
            let (shown, colored) = drawn(&emoji, glyph);
            assert!(shown > 200, "{text} shows {shown} pixels");
            assert!(colored > 100, "{text} has {colored} colored pixels");
        }
    }
}
