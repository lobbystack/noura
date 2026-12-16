//! `Orbs/Suggested.md`: the Default Orb's suggestions for Orbs Home.
//!
//! The file is Markdown with YAML frontmatter holding `hidden`, the
//! titles a person hid, and a checklist in the body: one item per
//! suggestion, with its reason on the next line indented by two spaces.
//! Parsing accepts a byte-order mark and CRLF line endings; serialization
//! writes the one canonical form. A file that breaks the format shows no
//! suggestions and a diagnostic, and Noura leaves it as it is.

use serde_json::Value;

/// Where the Default Orb writes its suggestions in the workspace.
pub const SUGGESTED_PATH: &str = "Orbs/Suggested.md";

/// The most suggestions one writing holds.
pub const MAX_SUGGESTIONS: usize = 5;

/// One suggestion from the Default Orb.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub title: String,
    pub reason: String,
}

impl Suggestion {
    /// A suggestion of `title` and `reason`, trimmed to one line each,
    /// or none when either is empty or holds a control character.
    pub fn new(title: &str, reason: &str) -> Option<Self> {
        let clean = |text: &str| {
            let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            (!line.is_empty() && !line.chars().any(char::is_control)).then_some(line)
        };
        Some(Self {
            title: clean(title)?,
            reason: clean(reason)?,
        })
    }
}

/// Why a suggestions file can't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuggestionsError {
    /// A stable code: `frontmatter_missing`, `frontmatter_invalid`,
    /// `hidden_invalid` or `body_invalid`.
    pub code: &'static str,
    pub message: &'static str,
}

impl std::fmt::Display for SuggestionsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.message)
    }
}

impl std::error::Error for SuggestionsError {}

/// The suggestions file: what was hidden, and the items in order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SuggestionsFile {
    pub hidden: Vec<String>,
    pub items: Vec<Suggestion>,
}

impl SuggestionsFile {
    /// Read `text`. A malformed file is an error and yields no
    /// suggestions.
    pub fn parse(text: &str) -> Result<Self, SuggestionsError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let text = text.replace("\r\n", "\n");
        let end = crate::frontmatter_end(&text).ok_or(SuggestionsError {
            code: "frontmatter_missing",
            message: "Suggested.md has no frontmatter.",
        })?;
        let yaml = &text[4..end - "\n---\n".len() + 1];
        let fields: Value = serde_yaml_ng::from_str(yaml).map_err(|_| SuggestionsError {
            code: "frontmatter_invalid",
            message: "Suggested.md's frontmatter can't be read.",
        })?;
        let Value::Object(fields) = fields else {
            return Err(SuggestionsError {
                code: "frontmatter_invalid",
                message: "Suggested.md's frontmatter can't be read.",
            });
        };
        if fields.keys().any(|key| key != "hidden") {
            return Err(SuggestionsError {
                code: "frontmatter_invalid",
                message: "Suggested.md's frontmatter holds a key Noura doesn't know.",
            });
        }
        let mut hidden: Vec<String> = Vec::new();
        match fields.get("hidden") {
            None | Some(Value::Null) => {}
            Some(Value::Array(values)) => {
                for value in values {
                    let Some(title) = value.as_str().map(clean_text) else {
                        return Err(SuggestionsError {
                            code: "hidden_invalid",
                            message: "Suggested.md's hidden list holds an entry that isn't text.",
                        });
                    };
                    if hidden.contains(&title) {
                        return Err(SuggestionsError {
                            code: "hidden_invalid",
                            message: "Suggested.md's hidden list names a title twice.",
                        });
                    }
                    hidden.push(title);
                }
            }
            Some(_) => {
                return Err(SuggestionsError {
                    code: "hidden_invalid",
                    message: "Suggested.md's hidden list isn't a list of titles.",
                });
            }
        }
        let body = &text[end..];
        let mut items: Vec<Suggestion> = Vec::new();
        let mut lines = body.lines().peekable();
        while let Some(line) = lines.next() {
            if line.trim().is_empty() {
                continue;
            }
            let Some(rest) = line.strip_prefix("- [ ] ") else {
                return Err(body_error());
            };
            let title = clean_text(rest);
            if title.is_empty() {
                return Err(body_error());
            }
            let Some(reason_line) = lines.next() else {
                return Err(body_error());
            };
            let Some(reason) = reason_line.strip_prefix("  ").map(clean_text) else {
                return Err(body_error());
            };
            if reason.is_empty() || reason_line.starts_with("   ") {
                return Err(body_error());
            }
            let suggestion = Suggestion { title, reason };
            if items.iter().any(|known| known.title == suggestion.title) {
                return Err(body_error());
            }
            items.push(suggestion);
        }
        Ok(Self { hidden, items })
    }

    /// The one canonical text of this file: frontmatter with `hidden` and
    /// one checklist item per suggestion, its reason on the next line.
    pub fn serialize(&self) -> String {
        let mut hidden: Vec<String> = Vec::new();
        for title in &self.hidden {
            let title = clean_text(title);
            if !title.is_empty() && !hidden.contains(&title) {
                hidden.push(title);
            }
        }
        let entries = [(
            "hidden",
            Value::Array(hidden.into_iter().map(Value::String).collect()),
        )];
        let mut text = crate::frontmatter_block(&entries)
            .unwrap_or_else(|_| "---\nhidden: []\n---\n".to_owned());
        for item in &self.items {
            let title = clean_text(&item.title);
            let reason = clean_text(&item.reason);
            if title.is_empty() {
                continue;
            }
            text.push_str("- [ ] ");
            text.push_str(&title);
            text.push('\n');
            if !reason.is_empty() {
                text.push_str("  ");
                text.push_str(&reason);
                text.push('\n');
            }
        }
        text
    }

    /// The suggestions shown, in order: those whose title isn't hidden.
    pub fn visible(&self) -> Vec<&Suggestion> {
        self.items
            .iter()
            .filter(|item| !self.hidden.iter().any(|hidden| hidden == &item.title))
            .collect()
    }

    /// Remove the suggestion titled `title`, as Start does.
    pub fn remove(&mut self, title: &str) {
        self.items.retain(|item| item.title != title);
    }

    /// Hide the suggestion titled `title`, as Hide does.
    pub fn hide(&mut self, title: &str) {
        if !self.hidden.iter().any(|hidden| hidden == title) {
            self.hidden.push(title.to_owned());
        }
        self.remove(title);
    }
}

/// `text` as one trimmed line, or empty when it holds a control character
/// or is blank.
fn clean_text(text: &str) -> String {
    let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().any(char::is_control) {
        String::new()
    } else {
        line
    }
}

fn body_error() -> SuggestionsError {
    SuggestionsError {
        code: "body_invalid",
        message: "Suggested.md's checklist can't be read.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/suggestions-v1.json"
        ))
        .unwrap()
    }

    #[test]
    fn the_shared_fixture_holds() {
        let fixture = fixture();
        for case in fixture["cases"].as_array().unwrap() {
            let name = &case["name"];
            let file = case["file"].as_str().unwrap();
            let items: Vec<Suggestion> = case["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| Suggestion {
                    title: item["title"].as_str().unwrap().to_owned(),
                    reason: item["reason"].as_str().unwrap().to_owned(),
                })
                .collect();
            let hidden: Vec<String> = case["hidden"]
                .as_array()
                .unwrap()
                .iter()
                .map(|title| title.as_str().unwrap().to_owned())
                .collect();
            let expected = SuggestionsFile { hidden, items };
            match SuggestionsFile::parse(file) {
                Ok(parsed) => {
                    assert!(case["error"].is_null(), "{name}: accepted");
                    assert_eq!(parsed, expected, "{name}");
                    if case.get("raw") != Some(&Value::Bool(true)) {
                        assert_eq!(parsed.serialize(), file, "{name}");
                    } else {
                        assert_eq!(
                            SuggestionsFile::parse(&parsed.serialize()).unwrap(),
                            expected,
                            "{name}"
                        );
                    }
                }
                Err(error) => {
                    assert_eq!(error.code, case["error"].as_str().unwrap(), "{name}");
                    assert!(!error.message.is_empty(), "{name}");
                }
            }
        }
    }

    #[test]
    fn a_hidden_item_stays_out_of_sight() {
        let mut file = SuggestionsFile {
            hidden: Vec::new(),
            items: vec![
                Suggestion::new("Draft the launch email", "Due Thursday").unwrap(),
                Suggestion::new("Summarize the call", "Transcript from Friday").unwrap(),
            ],
        };
        file.hide("Draft the launch email");
        let parsed = SuggestionsFile::parse(&file.serialize()).unwrap();
        assert_eq!(parsed.hidden, ["Draft the launch email"]);
        assert_eq!(parsed.visible().len(), 1);
        assert_eq!(parsed.visible()[0].title, "Summarize the call");
    }
}
