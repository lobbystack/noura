//! Maps Apple `calendar-color` hex strings to Noura's 8-color calendar palette.

/// RGB reference values matching Noura's calendar palette (`docs/workspace-format/v1.md`).
const PALETTE: [(&str, (i32, i32, i32)); 8] = [
    ("red", (220, 68, 55)),
    ("orange", (237, 137, 54)),
    ("yellow", (236, 196, 52)),
    ("green", (66, 165, 96)),
    ("blue", (59, 130, 246)),
    ("purple", (139, 92, 246)),
    ("brown", (141, 102, 74)),
    ("gray", (132, 138, 148)),
];

/// Map a hex color such as `#1badf8` or `#ff3b30ff` to the nearest Noura palette
/// name, defaulting to `"blue"` when the value cannot be parsed.
pub fn nearest_palette_color(raw: &str) -> &'static str {
    let Some((r, g, b)) = parse_hex_rgb(raw) else {
        return "blue";
    };
    PALETTE
        .iter()
        .min_by_key(|(_, (pr, pg, pb))| {
            let dr = r - pr;
            let dg = g - pg;
            let db = b - pb;
            dr * dr + dg * dg + db * db
        })
        .map_or("blue", |(name, _)| *name)
}

fn parse_hex_rgb(raw: &str) -> Option<(i32, i32, i32)> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if !matches!(hex.len(), 6 | 8) || !hex.is_ascii() {
        return None;
    }
    let r = i32::from(u8::from_str_radix(&hex[0..2], 16).ok()?);
    let g = i32::from(u8::from_str_radix(&hex[2..4], 16).ok()?);
    let b = i32::from(u8::from_str_radix(&hex[4..6], 16).ok()?);
    Some((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::nearest_palette_color;

    #[test]
    fn maps_hex_colors_to_nearest_palette_entry() {
        assert_eq!(nearest_palette_color("#ff0000"), "red");
        assert_eq!(nearest_palette_color("#3b82f6ff"), "blue");
        assert_eq!(nearest_palette_color("#22c55e"), "green");
        assert_eq!(nearest_palette_color("not-a-color"), "blue");
    }
}
