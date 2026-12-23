//! The files attached to a chat from outside the workspace: copies in the
//! `files` folder of the chat's folder, `Chats/<chat>/files/<name>`. They
//! are ordinary files whatever they hold. A Markdown one is never a note or
//! a managed object, even when its frontmatter says so, so a copy of a note
//! can't take that note's identity, its place in lists or its links.

/// The folder chats go in.
pub const CHATS_FOLDER: &str = "Chats";

/// The folder in a chat's folder that holds its attached files.
pub const CHAT_FILES_FOLDER: &str = "files";

/// The most bytes a name [`chat_file_name`] returns holds, which leaves
/// room for a number and for the temporary name a write uses first.
const MAX_NAME_BYTES: usize = 180;

/// The longest extension a cut name keeps, in bytes, with its dot.
const MAX_EXTENSION_BYTES: usize = 20;

/// The folder of the chat that the file at `path` is attached to, when it
/// is an attached file: `Chats/garden--abc123` for
/// `Chats/garden--abc123/files/photo.png`.
pub fn chat_of_file(path: &str) -> Option<&str> {
    let (top, rest) = path.split_once('/')?;
    let (chat, rest) = rest.split_once('/')?;
    let (files, name) = rest.split_once('/')?;
    (top.eq_ignore_ascii_case(CHATS_FOLDER)
        && files.eq_ignore_ascii_case(CHAT_FILES_FOLDER)
        && !chat.is_empty()
        && !name.is_empty())
    .then(|| &path[..top.len() + 1 + chat.len()])
}

/// The name an attached file called `given` gets: its last part, as
/// [`normalize_file_name`](crate::normalize_file_name) makes it work on
/// macOS, Windows and Linux, without the characters that would end or
/// change a `[[link]]` to it or reorder how it reads, and short enough for
/// every file system. `File` when nothing usable is left.
pub fn chat_file_name(given: &str) -> String {
    let last = given
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default();
    let mut name: String = last
        .chars()
        .filter(|character| !reorders(*character))
        .map(|character| match character {
            '[' => '(',
            ']' => ')',
            '#' | '^' | '|' => '-',
            other => other,
        })
        .collect();
    // A link reads `%20` as a space.
    if crate::links::link_path(&name) != name.trim() {
        name = name.replace('%', "-");
    }
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 && name.len() - dot <= MAX_EXTENSION_BYTES => name.split_at(dot),
        _ => (name.as_str(), ""),
    };
    let room = MAX_NAME_BYTES - extension.len();
    let mut end = stem.len().min(room);
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    let name = crate::normalize_file_name(&format!("{}{extension}", stem[..end].trim_end()));
    if name.is_empty() {
        "File".to_owned()
    } else {
        name
    }
}

/// Whether `character` shows nothing and changes the order the text around
/// it reads in, which can make `gnp.exe` look like an image.
fn reorders(character: char) -> bool {
    matches!(
        character,
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
    )
}

/// The embed that attaches the file at the workspace path `path` to a
/// message: `![[…]]` with the whole path, which leads to that file and no
/// other wherever the message is. A character that would end the link
/// stands as `%` and its code.
pub fn attachment_link(path: &str) -> String {
    let mut link = String::with_capacity(path.len() + 5);
    link.push_str("![[");
    let escape = crate::links::link_path(path) != path;
    for character in path.chars() {
        match character {
            '#' | '^' | '|' | '[' | ']' => link.push_str(&format!("%{:02X}", character as u32)),
            '%' if escape || path.contains(['#', '^', '|', '[', ']']) => link.push_str("%25"),
            other => link.push(other),
        }
    }
    link.push_str("]]");
    link
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::{LinkTargets, body_links};

    #[test]
    fn only_files_under_a_chats_files_folder_are_attached() {
        for (path, chat) in [
            ("Chats/a--1/files/photo.png", Some("Chats/a--1")),
            ("chats/a--1/files/deep/photo.png", Some("chats/a--1")),
            ("Chats/a--1/chat.md", None),
            ("Chats/a--1/messages/2026-01-01/m.md", None),
            ("Chats/a--1/files", None),
            ("Chats/files/photo.png", None),
            ("Notes/Chats/a/files/photo.png", None),
            ("Chats//files/photo.png", None),
        ] {
            assert_eq!(chat_of_file(path), chat, "{path}");
        }
    }

    #[test]
    fn names_work_everywhere_and_in_a_link() {
        for (given, name) in [
            ("photo.png", "photo.png"),
            ("../../etc/passwd", "passwd"),
            ("C:\\Users\\me\\CON.txt", "CON_.txt"),
            ("..", "File"),
            ("", "File"),
            ("/", "File"),
            ("a\0b\n.txt", "ab.txt"),
            ("what? [1] #2|3^4.png", "what (1) -2-3-4.png"),
            ("100%25.png", "100-25.png"),
            ("50%.png", "50%.png"),
            ("cute\u{202e}gnp.exe", "cutegnp.exe"),
            ("trailing. . ", "trailing"),
            (".env", "env"),
        ] {
            assert_eq!(chat_file_name(given), name, "{given:?}");
        }
        let long = chat_file_name(&format!("{}.jpeg", "é".repeat(400)));
        assert!(
            long.len() <= MAX_NAME_BYTES && long.ends_with("é.jpeg"),
            "{long}"
        );
        let odd = chat_file_name(&format!("a.{}", "x".repeat(400)));
        assert!(odd.len() <= MAX_NAME_BYTES, "{odd}");
    }

    #[test]
    fn an_attachment_link_leads_to_its_file_whatever_its_name() {
        let paths = [
            "photo.png",
            "Pictures/photo.png",
            "Pictures/a #1 [b]|c^d.png",
            "Pictures/50%.png",
            "Pictures/100%25.png",
            "Pictures/5% #2.png",
            "Chats/a--1/files/photo.png",
            "Notes/Plan.md",
        ];
        let targets = LinkTargets::new(paths);
        for path in paths {
            let text = attachment_link(path);
            let links = body_links(&text);
            assert_eq!(links.len(), 1, "{text}");
            assert!(links[0].embed);
            assert_eq!(
                targets
                    .resolve(
                        "Chats/a--1/messages/2026-01-01/m.md",
                        &text[links[0].target.clone()]
                    )
                    .as_deref(),
                Some(path),
                "{text}"
            );
        }
    }
}
