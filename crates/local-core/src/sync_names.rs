//! Local aliases for canonical sync paths on Windows
//! (docs/workspace-format/sync-v2.md §13).
//!
//! A sync operation always carries the path as it is on macOS, Linux, iOS
//! or Android: UTF-8, `/` between components. Windows forbids some of the
//! characters and shapes those systems allow, so a Windows device stores
//! each affected component under a reversible alias in the Unicode Private
//! Use Area, as WSL and Cygwin do, and decodes it before signing a change.
//!
//! Non-Windows platforms map every path to itself. The codec here is pure
//! and compiles on every platform so tests can exercise the Windows
//! mapping anywhere.

use std::ops::RangeInclusive;

/// The alias prefix that escapes a literal code point in the mapped range.
const ESCAPE: char = '\u{f0ff}';
/// Forbidden characters and trailing dots and spaces map to `0xf000 + byte`.
const MAPPED: RangeInclusive<u32> = 0xf000..=0xf07f;
/// The first character of a reserved Windows device name maps to
/// `0xf100 + byte`.
const RESERVED: RangeInclusive<u32> = 0xf100..=0xf17f;
/// Every character a canonical component cannot contain literally in an
/// alias: the mapped ranges and the escape character.
fn needs_escape(character: char) -> bool {
    matches!(character as u32, 0xf000..=0xf17f)
}

/// Windows device names, matched case-insensitively before the first dot.
const WINDOWS_DEVICES: &[&str] = &[
    "CON", "CONIN$", "CONOUT$", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5",
    "COM6", "COM7", "COM8", "COM9", "COM¹", "COM²", "COM³", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5",
    "LPT6", "LPT7", "LPT8", "LPT9", "LPT¹", "LPT²", "LPT³",
];

/// Whether Windows reserves `component` for a device, including when it
/// has a dot or trailing spaces after the device name.
fn reserved_component(component: &str) -> bool {
    let stem = component
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_uppercase();
    WINDOWS_DEVICES.contains(&stem.as_str())
}

/// Whether Windows forbids `character` in a file name, for reasons other
/// than its position at the end of a component.
fn forbidden(character: char) -> bool {
    matches!(
        character,
        '\u{0000}'..='\u{001f}' | '\u{007f}' | '"' | '*' | ':' | '<' | '>' | '?' | '\\' | '|'
    )
}

fn pua(character: char) -> char {
    char::from_u32(0xf000 + character as u32).expect("a private-use code point")
}

/// The byte offset where the trailing run of dots and spaces begins.
fn trailing_start(component: &str) -> usize {
    component
        .char_indices()
        .rev()
        .find(|(_, character)| !matches!(character, '.' | ' '))
        .map_or(0, |(index, character)| index + character.len_utf8())
}

/// Encodes one canonical path component into a name Windows accepts.
///
/// Most components stay unchanged. A forbidden character, control
/// character, or trailing dot or space maps to a Private Use character. A
/// component whose first dot-stem is a Windows device name maps its first
/// character. Any canonical character that already lies in that mapped
/// range, including the escape character, is escaped so distinct paths
/// never share an alias.
pub fn encode_component(component: &str) -> String {
    let reserved = reserved_component(component);
    let trailing = trailing_start(component);
    let mut out = String::with_capacity(component.len());
    for (index, character) in component.char_indices() {
        if index == 0 && reserved && character.is_ascii() {
            out.push(char::from_u32(0xf100 + u32::from(character as u8)).expect("a PUA copy"));
            continue;
        }
        if index >= trailing && matches!(character, '.' | ' ') {
            out.push(pua(character));
            continue;
        }
        if forbidden(character) {
            out.push(pua(character));
            continue;
        }
        if needs_escape(character) {
            out.push(ESCAPE);
            out.push(character);
            continue;
        }
        out.push(character);
    }
    out
}

/// Decodes a Windows local component back to its canonical path component.
/// Returns `None` when `local` is not an alias this codec produces.
pub fn decode_component(local: &str) -> Option<String> {
    let mut out = String::with_capacity(local.len());
    let mut characters = local.chars();
    while let Some(character) = characters.next() {
        let code = character as u32;
        if character == ESCAPE {
            let next = characters.next()?;
            if !needs_escape(next) {
                return None;
            }
            out.push(next);
        } else if MAPPED.contains(&code) {
            let byte = u8::try_from(code - 0xf000).ok()?;
            out.push(char::from(byte));
        } else if RESERVED.contains(&code) {
            let byte = u8::try_from(code - 0xf100).ok()?;
            if !byte.is_ascii() {
                return None;
            }
            out.push(char::from(byte));
        } else {
            out.push(character);
        }
    }
    if out.is_empty() || out == "." || out == ".." || out.contains('\0') || out.contains('/') {
        return None;
    }
    // A local name outside the codec's image could decode to a canonical
    // name whose alias is different. Rejecting it keeps decode the exact
    // inverse of encode and prevents two local names sharing a canonical
    // path.
    (encode_component(&out) == local).then_some(out)
}

/// Encodes a canonical sync path with `/` separators into a local Windows
/// relative path.
pub fn encode_path(path: &str) -> String {
    path.split('/')
        .map(encode_component)
        .collect::<Vec<_>>()
        .join("/")
}

/// Decodes a local Windows relative path into its canonical sync path.
/// Returns `None` when any component is not an alias this codec produces.
pub fn decode_path(local: &str) -> Option<String> {
    if local.is_empty() {
        return None;
    }
    local
        .split('/')
        .map(|component| {
            if component.is_empty() || component == "." || component == ".." {
                return None;
            }
            decode_component(component)
        })
        .collect::<Option<Vec<_>>>()
        .map(|parts| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(canonical: &str) -> String {
        let encoded = encode_path(canonical);
        assert_eq!(decode_path(&encoded).as_deref(), Some(canonical));
        assert_eq!(encoded.trim_end_matches(['.', ' ']), encoded);
        assert!(!encoded.chars().any(forbidden));
        encoded
    }

    #[test]
    fn forbidden_characters_map_to_private_use_and_back() {
        let encoded = round_trip("PDFs/HEC: Lecture 1.pdf");
        assert_eq!(encoded, "PDFs/HEC\u{f03a} Lecture 1.pdf");
        assert_eq!(
            round_trip("Notes/Question? | Draft*.md"),
            "Notes/Question\u{f03f} \u{f07c} Draft\u{f02a}.md"
        );
        assert_eq!(
            round_trip("a<b>c\"d\\e.md"),
            "a\u{f03c}b\u{f03e}c\u{f022}d\u{f05c}e.md"
        );
        for byte in 1u8..=0x1f {
            let canonical = format!("Note{}x.md", char::from(byte));
            round_trip(&canonical);
        }
        round_trip("Note\u{7f}.md");
    }

    #[test]
    fn literal_private_use_characters_do_not_collide_with_mapped_ones() {
        let colon = encode_path("Notes/a:b.md");
        let literal = encode_path("Notes/a\u{f03a}b.md");
        assert_eq!(colon, "Notes/a\u{f03a}b.md");
        assert_eq!(literal, "Notes/a\u{f0ff}\u{f03a}b.md");
        assert_ne!(colon, literal);
        assert_eq!(decode_path(&colon).as_deref(), Some("Notes/a:b.md"));
        assert_eq!(
            decode_path(&literal).as_deref(),
            Some("Notes/a\u{f03a}b.md")
        );
        // A literal escape character is escaped too.
        let escape = encode_path("Notes/a\u{f0ff}b.md");
        assert_eq!(escape, "Notes/a\u{f0ff}\u{f0ff}b.md");
        assert_eq!(decode_path(&escape).as_deref(), Some("Notes/a\u{f0ff}b.md"));
        // A double-escaped PUA maps back to the literal PUA, not the
        // character its unescaped form stands for.
        assert_eq!(
            decode_path("Notes/a\u{f0ff}\u{f0ff}\u{f03a}.md").as_deref(),
            Some("Notes/a\u{f0ff}:.md")
        );
    }

    #[test]
    fn percent_text_stays_literal_and_never_collides_with_a_mapped_character() {
        let percent = encode_path("Notes/a%3A.md");
        assert_eq!(percent, "Notes/a%3A.md");
        assert_eq!(decode_path(&percent).as_deref(), Some("Notes/a%3A.md"));
        assert_ne!(percent, encode_path("Notes/a:b.md"));
    }

    #[test]
    fn malformed_aliases_are_rejected() {
        assert_eq!(decode_component("a\u{f0ff}"), None);
        assert_eq!(decode_component("\u{f0ff}x"), None);
        assert_eq!(decode_component("\u{f02e}"), None);
        assert_eq!(decode_component("."), None);
        assert_eq!(decode_component(".."), None);
        assert_eq!(decode_path("../x"), None);
        assert_eq!(decode_path("a//b"), None);
        assert_eq!(decode_component("\u{f000}"), None);
    }

    #[test]
    fn reserved_device_names_map_their_first_character() {
        for (canonical, local) in [
            ("CON", "\u{f143}ON"),
            ("con", "\u{f163}on"),
            ("NUL.txt", "\u{f14e}UL.txt"),
            ("Notes/Com1.md", "Notes/\u{f143}om1.md"),
            ("LPT\u{b9}", "\u{f14c}PT\u{b9}"),
            ("CONIN$", "\u{f143}ONIN$"),
            ("CON .txt", "\u{f143}ON .txt"),
        ] {
            assert_eq!(round_trip(canonical), local);
        }
        assert_eq!(round_trip("CONSOLE.txt"), "CONSOLE.txt");
        assert_eq!(round_trip("con-notes.md"), "con-notes.md");
    }

    #[test]
    fn trailing_dots_and_spaces_map_only_at_the_end() {
        assert_eq!(round_trip("Notes/Plan."), "Notes/Plan\u{f02e}");
        assert_eq!(round_trip("Notes/Plan "), "Notes/Plan\u{f020}");
        assert_eq!(
            round_trip("Notes/Plan . . "),
            "Notes/Plan\u{f020}\u{f02e}\u{f020}\u{f02e}\u{f020}"
        );
        assert_eq!(round_trip("Notes/a.b c.md"), "Notes/a.b c.md");
        assert_eq!(round_trip(" "), "\u{f020}");
    }

    #[test]
    fn ordinary_names_are_unchanged() {
        for path in [
            "Notes/Plan.md",
            "PDFs/HEC — Deloitte Global.pdf",
            "Images/Été.jpg",
            ".noura-domain",
            ".noura/settings/calendar.yaml",
            ".agents/skills/pdf-forms/SKILL.md",
            "emoji/🎉.md",
        ] {
            assert_eq!(round_trip(path), path);
        }
    }
}
