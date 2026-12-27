//! The note editor's fonts: Public Sans, the desktop's interface font, with
//! egui's own and the system's behind it for the glyphs it lacks. See
//! docs/provenance/public-sans.md.

use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use epaint_default_fonts::NOTO_EMOJI_REGULAR;
use glyphon::{
    FontSystem,
    cosmic_text::Fallback,
    fontdb::{Database, Source},
};
use unicode_script::Script;

/// The faces the desktop's editor uses, upright then italic, each with a
/// weight axis.
const PUBLIC_SANS: [&[u8]; 6] = [
    include_bytes!("../../app-ui/assets/fonts/PublicSans-latin.ttf"),
    include_bytes!("../../app-ui/assets/fonts/PublicSans-latin-ext.ttf"),
    include_bytes!("../../app-ui/assets/fonts/PublicSans-vietnamese.ttf"),
    include_bytes!("../../app-ui/assets/fonts/PublicSans-latin-Italic.ttf"),
    include_bytes!("../../app-ui/assets/fonts/PublicSans-latin-ext-Italic.ttf"),
    include_bytes!("../../app-ui/assets/fonts/PublicSans-vietnamese-Italic.ttf"),
];

/// Every note's fonts. Reading the system's takes a while, so the first
/// note reads them and the others share them.
pub(crate) fn database() -> Database {
    static FONTS: OnceLock<Database> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut fonts = editor_egui::fonts::default_font_database();
            // A simulator keeps the system's folders under a root of its own.
            let root = std::env::var_os("SIMULATOR_ROOT").map_or_else(|| "/".into(), PathBuf::from);
            fonts.load_fonts_dir(root.join("System/Library/Fonts"));
            // Outlines, from the crate egui's own fonts come from, for an
            // emoji the system's font lacks. The desktop leaves them out.
            fonts.load_font_source(Source::Binary(Arc::new(NOTO_EMOJI_REGULAR)));
            editor_egui::fonts::prefer_sans(&mut fonts, PUBLIC_SANS);
            fonts
        })
        .clone()
}

/// A note's font system, which looks for the glyphs Public Sans lacks in the
/// font iOS itself uses for them.
pub(crate) fn font_system() -> FontSystem {
    FontSystem::new_with_locale_and_db_and_fallback("en-US".into(), database(), SystemFallback)
}

struct SystemFallback;

impl Fallback for SystemFallback {
    fn common_fallback(&self) -> &[&'static str] {
        &[
            "System Font",
            // Core Text draws these: see `crate::emoji`.
            "Apple Color Emoji",
            "Noto Emoji",
            "emoji",
            "Apple Symbols",
            "Hiragino Sans",
            "Menlo",
        ]
    }

    fn forbidden_fallback(&self) -> &[&'static str] {
        &[".LastResort"]
    }

    fn script_fallback(&self, script: Script, _locale: &str) -> &[&'static str] {
        match script {
            Script::Arabic => &[".SF Arabic", "Geeza Pro"],
            Script::Armenian => &[".SF Armenian", "Noto Sans Armenian"],
            Script::Bengali => &["Kohinoor Bangla"],
            Script::Devanagari => &["Kohinoor Devanagari"],
            Script::Ethiopic => &["Kefa III", "Kefa"],
            Script::Georgian => &[".SF Georgian"],
            Script::Gujarati => &["Kohinoor Gujarati"],
            Script::Gurmukhi => &["Mukta Mahee"],
            Script::Han => &["PingFang SC", "Hiragino Sans"],
            Script::Hangul => &["Apple SD Gothic Neo"],
            Script::Hebrew => &[".SF Hebrew", "Arial Hebrew"],
            Script::Hiragana | Script::Katakana => &["Hiragino Sans"],
            Script::Kannada => &["Noto Sans Kannada"],
            Script::Khmer => &["Khmer Sangam MN"],
            Script::Lao => &["Lao Sangam MN"],
            Script::Malayalam => &["Malayalam Sangam MN"],
            Script::Myanmar => &["Myanmar Sangam MN", "Noto Sans Myanmar"],
            Script::Oriya => &["Noto Sans Oriya"],
            Script::Sinhala => &["Sinhala Sangam MN"],
            Script::Tamil => &["Tamil Sangam MN"],
            Script::Telugu => &["Kohinoor Telugu"],
            Script::Thai => &["Thonburi"],
            Script::Tibetan => &["Kailasa"],
            _ => &[],
        }
    }
}

/// The font and glyph of each part of `text` that takes any width.
#[cfg(all(test, target_vendor = "apple"))]
pub(crate) fn glyphs_of(text: &str) -> Vec<(glyphon::fontdb::ID, u16)> {
    use glyphon::{Attrs, Buffer, Family, Metrics, Shaping};
    let mut fonts = font_system();
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(16.0, 20.0));
    let attrs = Attrs::new().family(Family::SansSerif);
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fonts, false);
    buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.iter())
        .filter(|glyph| glyph.w > 0.0)
        .map(|glyph| (glyph.font_id, glyph.glyph_id))
        .collect()
}

#[cfg(test)]
mod tests {
    use glyphon::{Attrs, Buffer, Family, Metrics, Shaping};

    /// The font each run of `text` is drawn with, and whether it has the glyph.
    fn fonts_of(text: &str) -> Vec<(String, String, bool)> {
        let mut fonts = super::font_system();
        let mut buffer = Buffer::new(&mut fonts, Metrics::new(16.0, 20.0));
        let attrs = Attrs::new().family(Family::SansSerif);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut fonts, false);
        let mut found = Vec::new();
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let family = fonts
                    .db()
                    .face(glyph.font_id)
                    .map(|face| face.families[0].0.clone())
                    .unwrap_or_default();
                let part = run.text[glyph.start..glyph.end].to_owned();
                found.push((part, family, glyph.glyph_id != 0));
            }
        }
        found
    }

    #[test]
    fn emoji_have_a_glyph_without_the_systems_fonts() {
        for (part, family, drawn) in fonts_of("Party 🎉 ✅ 🚀 ❤ 📌") {
            assert!(drawn, "{part:?} has no glyph in {family}");
        }
    }
}
