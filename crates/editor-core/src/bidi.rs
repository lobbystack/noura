//! Bidirectional text helpers: paragraph base direction detection (UAX #9
//! P2/P3 first-strong after skipping leading Markdown block syntax), YAML
//! frontmatter `dir:` override parsing, and cursive-script detection so
//! headings never break Arabic joining with letter spacing.

use unicode_bidi::BidiClass;

/// Base writing direction for a block or document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}

impl Direction {
    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Rtl)
    }
}

/// Parses an explicit `dir:` value from YAML frontmatter text.
///
/// Accepts `dir: rtl` or `dir: ltr` (case-insensitive, optionally single- or
/// double-quoted, with optional inline `#` comment). `dir: auto` and missing
/// or unrecognized values return `None` so callers fall back to per-paragraph
/// detection.
pub fn parse_frontmatter_direction(frontmatter: &str) -> Option<Direction> {
    for line in frontmatter.lines() {
        let trimmed_end = line.trim_end_matches('\r');
        // Top-level YAML key only (no leading indentation).
        if trimmed_end.starts_with([' ', '\t']) {
            continue;
        }
        let Some((key, raw_value)) = trimmed_end.split_once(':') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("dir") {
            continue;
        }
        let value = strip_yaml_comment(raw_value.trim());
        let unquoted = unquote_yaml_scalar(value.trim());
        if unquoted.eq_ignore_ascii_case("rtl") {
            return Some(Direction::Rtl);
        } else if unquoted.eq_ignore_ascii_case("ltr") {
            return Some(Direction::Ltr);
        } else if unquoted.eq_ignore_ascii_case("auto") {
            return None;
        }
    }
    None
}

fn strip_yaml_comment(value: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut prev_ws = true;
    for (idx, ch) in value.char_indices() {
        match quote {
            Some(q) if ch == q => {
                quote = None;
                prev_ws = false;
            }
            Some(_) => prev_ws = false,
            None => {
                if matches!(ch, '"' | '\'') && prev_ws {
                    quote = Some(ch);
                    prev_ws = false;
                } else if ch == '#' && prev_ws {
                    return &value[..idx];
                } else {
                    prev_ws = ch.is_whitespace();
                }
            }
        }
    }
    value
}

fn unquote_yaml_scalar(value: &str) -> &str {
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

/// Strips leading Markdown block markers from a line so first-strong BiDi
/// detection inspects the content rather than `# `, `- `, `- [ ] `, `1. `,
/// or `> `.
pub fn strip_leading_markdown_prefix(mut text: &str) -> &str {
    loop {
        text = text.trim_start_matches([' ', '\t']);

        // Blockquote marker `>` (may repeat for nested quotes).
        if let Some(rest) = text.strip_prefix('>') {
            text = rest;
            continue;
        }

        // ATX heading marker `#`..`######` followed by whitespace or end.
        let hashes = text.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) {
            let rest = &text[hashes..];
            if rest.is_empty() || rest.starts_with([' ', '\t']) {
                text = rest;
                continue;
            }
        }

        // Bullet list marker `- `, `* `, `+ `.
        if let Some(first) = text.as_bytes().first()
            && matches!(first, b'-' | b'*' | b'+')
        {
            let rest = &text[1..];
            if rest.starts_with([' ', '\t']) {
                text = rest.trim_start_matches([' ', '\t']);
                // Optional GFM task checkbox right after the list marker.
                if let Some(after_box) = strip_task_checkbox(text) {
                    text = after_box;
                }
                continue;
            }
        }

        // Ordered list marker `1. ` or `12) `.
        let digits = text.bytes().take_while(|b| b.is_ascii_digit()).count();
        if (1..=9).contains(&digits)
            && let Some(delim) = text.as_bytes().get(digits)
            && matches!(delim, b'.' | b')')
        {
            let rest = &text[digits + 1..];
            if rest.starts_with([' ', '\t']) {
                text = rest.trim_start_matches([' ', '\t']);
                if let Some(after_box) = strip_task_checkbox(text) {
                    text = after_box;
                }
                continue;
            }
        }

        // Standalone task checkbox (when `line_content` already stripped `- `).
        if let Some(after_box) = strip_task_checkbox(text) {
            text = after_box;
            continue;
        }

        break;
    }
    text
}

fn strip_task_checkbox(text: &str) -> Option<&str> {
    let rest = text
        .strip_prefix("[ ]")
        .or_else(|| text.strip_prefix("[x]"))
        .or_else(|| text.strip_prefix("[X]"))?;
    if rest.is_empty() || rest.starts_with([' ', '\t']) {
        Some(rest)
    } else {
        None
    }
}

/// Detects paragraph base direction via UAX #9 P2/P3 (first strong character),
/// after stripping leading Markdown block syntax. Returns `None` when the text
/// contains no strong directional characters.
pub fn detect_paragraph_direction(text: &str) -> Option<Direction> {
    let stripped = strip_leading_markdown_prefix(text);
    if stripped.is_empty() {
        return None;
    }
    match unicode_bidi::get_base_direction(stripped) {
        unicode_bidi::Direction::Rtl => Some(Direction::Rtl),
        unicode_bidi::Direction::Ltr => Some(Direction::Ltr),
        unicode_bidi::Direction::Mixed => None,
    }
}

/// Returns `true` when `text` contains any strong RTL character or explicit
/// RTL formatting control (Arabic, Persian, Urdu, Hebrew, Syriac, Thaana,
/// N'Ko, etc.). Pure ASCII returns `false` immediately.
pub fn contains_rtl_char(text: &str) -> bool {
    if text.is_ascii() {
        return false;
    }
    text.chars().any(|c| {
        matches!(
            unicode_bidi::bidi_class(c),
            BidiClass::R | BidiClass::AL | BidiClass::RLE | BidiClass::RLO | BidiClass::RLI
        )
    })
}

/// Returns `true` when `c` belongs to a cursive-joining script where positive
/// or negative letter spacing breaks glyph connections.
pub fn is_cursive_script_char(c: char) -> bool {
    matches!(
        c,
        '\u{0600}'..='\u{06FF}'   // Arabic (includes Persian, Urdu, Kurdish)
        | '\u{0700}'..='\u{074F}' // Syriac
        | '\u{0750}'..='\u{077F}' // Arabic Supplement
        | '\u{07C0}'..='\u{07FF}' // N'Ko
        | '\u{0840}'..='\u{085F}' // Mandaic
        | '\u{0860}'..='\u{086F}' // Syriac Supplement
        | '\u{0870}'..='\u{089F}' // Arabic Extended-B
        | '\u{08A0}'..='\u{08FF}' // Arabic Extended-A
        | '\u{1800}'..='\u{18AF}' // Mongolian
        | '\u{200D}'              // Zero-Width Joiner
        | '\u{FB50}'..='\u{FDFF}' // Arabic Presentation Forms-A
        | '\u{FE70}'..='\u{FEFF}' // Arabic Presentation Forms-B
        | '\u{10D00}'..='\u{10D3F}' // Hanifi Rohingya
        | '\u{1E900}'..='\u{1E95F}' // Adlam
    )
}

/// Returns `true` when `text` contains any character from a cursive-joining
/// script. Pure ASCII returns `false` immediately.
pub fn contains_cursive_script(text: &str) -> bool {
    if text.is_ascii() {
        return false;
    }
    text.chars().any(is_cursive_script_char)
}

/// Returns `true` when `text` should disable heading letter spacing (tracking)
/// because it contains a cursive-joining script, a connected Indic/SE-Asian
/// script (such as Devanagari's top Shirorekha bar), or any multi-codepoint
/// grapheme cluster where `cosmic-text` 0.19 applies negative letter spacing
/// to zero-width marks and moves the next glyph backward.
pub fn disables_letter_spacing(text: &str) -> bool {
    if text.is_ascii() {
        return false;
    }
    use unicode_segmentation::UnicodeSegmentation as _;
    text.chars().any(|c| {
        is_cursive_script_char(c)
            || matches!(
                c,
                '\u{0591}'..='\u{05C7}'   // Hebrew cantillation and niqqud marks
                | '\u{0900}'..='\u{0DFF}' // Indic (Devanagari .. Malayalam)
                | '\u{0E00}'..='\u{0EFF}' // Thai, Lao
                | '\u{0F00}'..='\u{0FFF}' // Tibetan
                | '\u{1000}'..='\u{109F}' // Myanmar
                | '\u{1780}'..='\u{17FF}' // Khmer
            )
    }) || text
        .graphemes(true)
        .any(|g| g.chars().next().is_some_and(|c| g.len() > c.len_utf8()))
}

/// Returns `true` for Arabic/Persian/Urdu letters and ZWJ that participate in
/// contextual shaping, used to preserve joining across inline formatting runs
/// (such as bold or italic inside a single word).
pub fn is_arabic_joining_char(c: char) -> bool {
    matches!(
        c,
        '\u{0620}'..='\u{064A}'
        | '\u{066E}'..='\u{06D5}'
        | '\u{06EE}'..='\u{06EF}'
        | '\u{06FA}'..='\u{06FF}'
        | '\u{0750}'..='\u{077F}'
        | '\u{0870}'..='\u{089F}'
        | '\u{08A0}'..='\u{08FF}'
        | '\u{200D}'
    )
}

/// Returns `true` for Arabic/Persian/Urdu dual-joining letters (letters that
/// connect on both sides, excluding right-only letters such as ا د ذ ر ز و ة).
/// Used when injecting ZWJ context across inline weight/style boundaries so
/// right-only letters don't receive spurious joiners.
pub fn is_arabic_left_joining_char(c: char) -> bool {
    if !is_arabic_joining_char(c) {
        return false;
    }
    !matches!(
        c,
        '\u{0621}'..='\u{0625}' // ء آ أ ؤ إ
        | '\u{0627}'            // ا
        | '\u{0629}'            // ة
        | '\u{062F}'..='\u{0632}' // د ذ ر ز
        | '\u{0648}'            // و
        | '\u{0671}'..='\u{0673}' // ٱ ٲ ٳ
        | '\u{0675}'..='\u{0677}' // ٵ ٶ ٷ
        | '\u{0688}'..='\u{0699}' // ڈ .. ڙ (including Persian ژ \u{0698})
        | '\u{06C0}'            // ۀ
        | '\u{06C3}'..='\u{06CB}' // ۃ .. ۋ
        | '\u{06CD}'            // ۍ
        | '\u{06CF}'            // ۏ
        | '\u{06D2}'..='\u{06D3}' // ے ۓ
        | '\u{06D5}'            // ە
        | '\u{06EE}'..='\u{06EF}' // ۮ ۯ
    )
}
