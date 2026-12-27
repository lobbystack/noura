//! The note editor's fonts: Public Sans, the desktop's interface font, with
//! egui's own and the system's behind it for the glyphs it lacks. See
//! docs/provenance/public-sans.md.

use std::{path::PathBuf, sync::OnceLock};

use glyphon::fontdb::Database;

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
            editor_egui::fonts::prefer_sans(&mut fonts, PUBLIC_SANS);
            fonts
        })
        .clone()
}
