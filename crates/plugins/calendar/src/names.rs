//! A typed name as a file name, by the workspace format's rules for
//! names, which `docs/workspace-format/v1.md` sets out under Names. The
//! Projects plugin keeps the same rules; the tests check both against
//! `workspace-format`'s own function, so none can drift apart.

use jiff::civil::Date;

/// The longest file name, in characters, that [`file_name`] keeps.
const MAX_FILE_NAME_CHARS: usize = 200;

/// Turn a typed name into a file name that works on macOS, Windows and
/// Linux: no path separators, no characters macOS or Windows reject, no
/// leading dots, no surrounding spaces, no trailing dots, at most 200
/// characters, and an underscore after a name Windows keeps for a device.
/// Empty when nothing is left.
pub(crate) fn file_name(typed: &str) -> String {
    let kept: String = typed
        .chars()
        .filter(|character| {
            !character.is_control()
                && !matches!(
                    character,
                    '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
                )
        })
        .collect();
    let dot_or_space = |character: char| character == '.' || character.is_whitespace();
    let name = kept.trim_start_matches(dot_or_space).trim_end();
    let cut: String = name.chars().take(MAX_FILE_NAME_CHARS).collect();
    let name = cut.trim_end_matches(dot_or_space);
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    if is_windows_device_name(stem) {
        let (stem, rest) = name.split_at(stem.len());
        return format!("{stem}_{rest}");
    }
    name.to_owned()
}

/// Whether Windows keeps `name` for a device: `CON`, `PRN`, `AUX`, `NUL`,
/// or `COM` or `LPT` followed by a digit from 1 to 9, in any letter case.
fn is_windows_device_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    match upper.as_str() {
        "CON" | "PRN" | "AUX" | "NUL" => true,
        _ => {
            upper.len() == 4
                && (upper.starts_with("COM") || upper.starts_with("LPT"))
                && matches!(upper.as_bytes()[3], b'1'..=b'9')
        }
    }
}

/// The path that renames the file at `path` to `name`, in the same
/// folder.
pub(crate) fn renamed(path: &str, name: &str) -> String {
    match path.rsplit_once('/') {
        Some((folder, _)) => format!("{folder}/{name}.md"),
        None => format!("{name}.md"),
    }
}

/// The folder where the events beside the file at `path` belong: its own,
/// or the one above when it's in a folder named after a date.
fn home(path: &str) -> &str {
    let Some((folder, _)) = path.rsplit_once('/') else {
        return "";
    };
    let (above, name) = folder.rsplit_once('/').unwrap_or(("", folder));
    let dated = name.len() == 10 && name.parse::<Date>().is_ok();
    if dated { above } else { folder }
}

/// The paths to try, in order, for a new event `title` whose first date is
/// `date`, beside the one at `path`: where it belongs, then a folder named
/// after the date, and then with a number there. The title is the file's
/// name, so a number would show.
pub(crate) fn beside(path: &str, title: &str, date: Date) -> impl Iterator<Item = String> {
    /// How many events of one name a date can hold.
    const MOST: usize = 1_000;
    let home = home(path);
    let folder = if home.is_empty() {
        String::new()
    } else {
        format!("{home}/")
    };
    let title = title.to_owned();
    let mut first = Some(format!("{folder}{title}.md"));
    let mut number = 0;
    std::iter::from_fn(move || {
        first.take().or_else(|| {
            let suffix = match number {
                0 => String::new(),
                _ => format!(" {number}"),
            };
            number += 1;
            let room = MAX_FILE_NAME_CHARS - suffix.chars().count();
            let stem: String = title.chars().take(room).collect();
            Some(format!("{folder}{date}/{}{suffix}.md", stem.trim_end()))
        })
    })
    .take(MOST)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn typed_names_become_file_names_as_the_format_fixture_says() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../docs/workspace-format/fixtures/conformance-v1.json"
        ))
        .unwrap();
        for case in fixture["file_names"].as_array().unwrap() {
            let typed = case["typed"].as_str().unwrap();
            assert_eq!(
                file_name(typed),
                case["name"].as_str().unwrap(),
                "{typed:?}"
            );
            assert_eq!(
                file_name(typed),
                workspace_format::normalize_file_name(typed),
                "{typed:?}"
            );
        }
    }

    #[test]
    fn a_new_event_takes_the_first_free_place_the_fixture_says() {
        let fixture: Value =
            serde_json::from_str(include_str!("../fixtures/event-paths-v1.json")).unwrap();
        let text = |case: &Value, key: &str| case[key].as_str().unwrap().to_owned();
        for case in fixture["cases"].as_array().unwrap() {
            let taken = case["taken"].as_array().unwrap();
            let date = text(case, "date").parse().unwrap();
            let path = beside(&text(case, "beside"), &text(case, "title"), date)
                .find(|path| taken.iter().all(|taken| taken != path))
                .unwrap();
            assert_eq!(path, text(case, "path"), "{}", case["name"]);
        }
    }

    #[test]
    fn a_long_title_leaves_room_for_its_number() {
        let title = "a".repeat(MAX_FILE_NAME_CHARS);
        let path = beside("Events/One.md", &title, "2027-01-04".parse().unwrap())
            .nth(2)
            .unwrap();
        let name = path.rsplit_once('/').unwrap().1.trim_end_matches(".md");
        assert_eq!(name.chars().count(), MAX_FILE_NAME_CHARS);
        assert!(name.ends_with("a 1"));
    }

    #[test]
    fn a_rename_keeps_the_folder() {
        assert_eq!(renamed("Calendars/Work.md", "Home"), "Calendars/Home.md");
        assert_eq!(renamed("Work.md", "Home"), "Home.md");
    }
}
