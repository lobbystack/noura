//! A plugin's settings file (docs/workspace-format/v1.md, Plugin settings):
//! one YAML mapping per plugin. A workspace keeps the settings that belong
//! to it at `.noura/settings/<plugin-id>.yaml`, which syncs, and a device
//! keeps its own in the app data folder in the same form. Plugins exchange
//! the mapping as a JSON object, so a file holds only JSON-compatible
//! values, and the serializer writes it the same way every time: keys
//! sorted at every depth, as libyaml writes them.

use serde_json::{Map, Value};
use thiserror::Error;

/// The folder that holds each plugin's workspace settings.
pub const PLUGIN_SETTINGS_FOLDER: &str = ".noura/settings";

/// The extension of a settings file.
pub const PLUGIN_SETTINGS_EXTENSION: &str = "yaml";

/// The largest settings file, in bytes, that Noura reads or writes.
pub const PLUGIN_SETTINGS_MAX_BYTES: usize = 1 << 20;

/// Why a settings file or a plugin's settings can't be read or written.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PluginSettingsError {
    /// The plugin ID breaks the rule of `enabled_plugins`.
    #[error("Plugin identifiers use lowercase letters, digits, and hyphens")]
    InvalidPluginId,
    /// The file, or the settings written out, pass
    /// [`PLUGIN_SETTINGS_MAX_BYTES`].
    #[error("Plugin settings are limited to 1 MiB")]
    TooLarge,
    /// The bytes aren't UTF-8 YAML that holds a mapping of JSON-compatible
    /// values. Holds what's wrong, for the person who edits the file.
    #[error("{0}")]
    Invalid(String),
}

/// The workspace-relative path of the plugin `plugin_id`'s settings file.
pub fn plugin_settings_path(plugin_id: &str) -> Result<String, PluginSettingsError> {
    Ok(format!(
        "{PLUGIN_SETTINGS_FOLDER}/{}",
        plugin_settings_file_name(plugin_id)?
    ))
}

/// The file name of the plugin `plugin_id`'s settings, in the workspace's
/// settings folder or this device's.
pub fn plugin_settings_file_name(plugin_id: &str) -> Result<String, PluginSettingsError> {
    if !crate::valid_plugin_id(plugin_id) {
        return Err(PluginSettingsError::InvalidPluginId);
    }
    Ok(format!("{plugin_id}.{PLUGIN_SETTINGS_EXTENSION}"))
}

/// The plugin whose settings file the workspace-relative `path` is, or
/// `None` for any other path, such as a copy sync made beside it.
pub fn plugin_of_settings_path(path: &str) -> Option<&str> {
    let name = path
        .strip_prefix(PLUGIN_SETTINGS_FOLDER)?
        .strip_prefix('/')?;
    let id = name
        .strip_suffix(PLUGIN_SETTINGS_EXTENSION)?
        .strip_suffix('.')?;
    crate::valid_plugin_id(id).then_some(id)
}

/// Whether `path` names a file directly in the settings folder whose name
/// doesn't start with a dot: the files that sync carries there, settings
/// files and the copies a sync conflict leaves beside them.
pub fn is_in_plugin_settings_folder(path: &str) -> bool {
    path.strip_prefix(PLUGIN_SETTINGS_FOLDER)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|name| {
            !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\0'])
        })
}

/// The most characters a person's name keeps.
pub const PERSON_NAME_MAX_CHARS: usize = 40;

/// The settings ID of the file that holds what the account `account_hex`
/// tells the workspace's other members about itself. No plugin may take it.
pub fn person_settings_id(account_hex: &str) -> String {
    format!("person-{account_hex}")
}

/// Whether `id` has the form that [`person_settings_id`] gives.
pub fn is_person_settings_id(id: &str) -> bool {
    id.strip_prefix("person-").is_some_and(|account| {
        account.len() == 32
            && account
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// `name` as others may see it: one line without control characters or marks
/// that turn the text around it, at most [`PERSON_NAME_MAX_CHARS`]
/// characters, or `None` when nothing is left.
pub fn person_name(name: &str) -> Option<String> {
    let turns = |c: char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let spaced: String = name
        .chars()
        .filter(|c| !turns(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let short: String = words
        .join(" ")
        .chars()
        .take(PERSON_NAME_MAX_CHARS)
        .collect();
    let short = short.trim_end();
    (!short.is_empty()).then(|| short.to_owned())
}

/// Reads a settings file. A file that holds nothing, or only a YAML
/// document with no value, reads as no settings. A byte-order mark is
/// skipped.
pub fn parse_plugin_settings(bytes: &[u8]) -> Result<Map<String, Value>, PluginSettingsError> {
    if bytes.len() > PLUGIN_SETTINGS_MAX_BYTES {
        return Err(PluginSettingsError::TooLarge);
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| PluginSettingsError::Invalid("The file isn't UTF-8.".to_owned()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let value: Value = serde_yaml_ng::from_str(text)
        .map_err(|error| PluginSettingsError::Invalid(format!("Invalid YAML: {error}")))?;
    match value {
        Value::Null => Ok(Map::new()),
        Value::Object(settings) => Ok(settings),
        _ => Err(PluginSettingsError::Invalid(
            "The file must hold a mapping of keys to values.".to_owned(),
        )),
    }
}

/// Reads settings a plugin hands over as JSON: an object, whose bytes
/// once written fit [`PLUGIN_SETTINGS_MAX_BYTES`].
pub fn plugin_settings_from_json(json: &str) -> Result<Map<String, Value>, PluginSettingsError> {
    if json.len() > PLUGIN_SETTINGS_MAX_BYTES {
        return Err(PluginSettingsError::TooLarge);
    }
    match serde_json::from_str(json) {
        Ok(Value::Object(settings)) => Ok(settings),
        Ok(_) => Err(PluginSettingsError::Invalid(
            "Settings must be a JSON object.".to_owned(),
        )),
        Err(error) => Err(PluginSettingsError::Invalid(format!(
            "Invalid JSON: {error}"
        ))),
    }
}

/// Writes settings as a file's bytes: a YAML mapping with its keys sorted
/// at every depth, or `{}` and a line feed for no settings.
pub fn serialize_plugin_settings(
    settings: &Map<String, Value>,
) -> Result<Vec<u8>, PluginSettingsError> {
    let mut entries: Vec<(&str, Value)> = settings
        .iter()
        .map(|(key, value)| (key.as_str(), value.clone()))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    let yaml = if entries.is_empty() {
        "{}\n".to_owned()
    } else {
        crate::frontmatter_yaml(&entries)
            .map_err(|_| PluginSettingsError::Invalid("The settings can't be written.".into()))?
    };
    if yaml.len() > PLUGIN_SETTINGS_MAX_BYTES {
        return Err(PluginSettingsError::TooLarge);
    }
    Ok(yaml.into_bytes())
}

/// The settings as the JSON a plugin reads.
pub fn plugin_settings_to_json(settings: &Map<String, Value>) -> String {
    Value::Object(settings.clone()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_persons_name_is_one_short_line() {
        assert_eq!(person_name("  Ana\n Lima ").as_deref(), Some("Ana Lima"));
        assert_eq!(person_name("\u{202e}Ben").as_deref(), Some("Ben"));
        assert_eq!(person_name("名前 🙂").as_deref(), Some("名前 🙂"));
        assert_eq!(person_name(" \t"), None);
        assert_eq!(person_name(&"é".repeat(90)).unwrap().chars().count(), 40);
        let id = person_settings_id("00112233445566778899aabbccddeeff");
        assert!(is_person_settings_id(&id) && crate::valid_plugin_id(&id));
        assert!(!is_person_settings_id("person-finder"));
    }

    #[test]
    fn the_shared_fixture_holds() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/plugin-settings-v1.json"
        ))
        .unwrap();
        for case in fixture["paths"].as_array().unwrap() {
            let path = case["path"].as_str().unwrap();
            assert_eq!(
                plugin_of_settings_path(path),
                case["plugin"].as_str(),
                "{path}"
            );
            if let Some(plugin) = case["plugin"].as_str() {
                assert_eq!(plugin_settings_path(plugin).unwrap(), path);
            }
        }
        for case in fixture["writes"].as_array().unwrap() {
            let name = &case["name"];
            let settings = plugin_settings_from_json(case["json"].as_str().unwrap()).unwrap();
            let bytes = serialize_plugin_settings(&settings).unwrap();
            assert_eq!(
                String::from_utf8(bytes.clone()).unwrap(),
                case["yaml"].as_str().unwrap(),
                "{name}"
            );
            assert_eq!(parse_plugin_settings(&bytes).unwrap(), settings, "{name}");
        }
        for case in fixture["reads"].as_array().unwrap() {
            let name = &case["name"];
            let read = parse_plugin_settings(case["yaml"].as_str().unwrap().as_bytes());
            match case["error"].as_str() {
                Some("invalid") => {
                    assert!(
                        matches!(read, Err(PluginSettingsError::Invalid(_))),
                        "{name}"
                    )
                }
                Some(other) => panic!("unknown error {other}"),
                None => {
                    let expected: Value =
                        serde_json::from_str(case["json"].as_str().unwrap()).unwrap();
                    assert_eq!(Value::Object(read.unwrap()), expected, "{name}");
                }
            }
        }
    }

    #[test]
    fn a_settings_path_names_the_plugin_and_nothing_else() {
        assert_eq!(
            plugin_settings_path("calendar").unwrap(),
            ".noura/settings/calendar.yaml"
        );
        assert_eq!(
            plugin_of_settings_path(".noura/settings/calendar.yaml"),
            Some("calendar")
        );
        for path in [
            ".noura/settings/calendar (2).yaml",
            ".noura/settings/Calendar.yaml",
            ".noura/settings/calendar.yml",
            ".noura/settings/a/calendar.yaml",
            ".noura/settings/.yaml",
            "Settings/calendar.yaml",
        ] {
            assert_eq!(plugin_of_settings_path(path), None, "{path}");
        }
        assert_eq!(
            plugin_settings_path("../x"),
            Err(PluginSettingsError::InvalidPluginId)
        );
        assert!(is_in_plugin_settings_folder(
            ".noura/settings/calendar (2).yaml"
        ));
        assert!(!is_in_plugin_settings_folder(".noura/settings/.DS_Store"));
        assert!(!is_in_plugin_settings_folder(".noura/settings/a/b.yaml"));
        assert!(!is_in_plugin_settings_folder(".noura/settings/"));
        assert!(!is_in_plugin_settings_folder(".noura/settings/a\0b.yaml"));
        assert!(is_in_plugin_settings_folder(".noura/settings/a.yaml:x"));
        assert!(is_in_plugin_settings_folder(".noura/settings/a\\..\\x"));
        assert!(is_in_plugin_settings_folder(".noura/settings/CON"));
    }

    #[test]
    fn serializing_sorts_keys_at_every_depth_and_round_trips() {
        let settings = plugin_settings_from_json(
            r#"{"z":1,"a":{"y":[{"b":2,"a":1}],"x":null},"prompt":"Line one\nLine two\n"}"#,
        )
        .unwrap();
        let bytes = serialize_plugin_settings(&settings).unwrap();
        assert_eq!(
            String::from_utf8(bytes.clone()).unwrap(),
            "a:\n  x: null\n  y:\n  - a: 1\n    b: 2\nprompt: |\n  Line one\n  Line two\nz: 1\n"
        );
        assert_eq!(parse_plugin_settings(&bytes).unwrap(), settings);
        assert_eq!(
            serialize_plugin_settings(&parse_plugin_settings(&bytes).unwrap()).unwrap(),
            bytes
        );
    }

    #[test]
    fn no_settings_write_an_empty_mapping_and_an_empty_file_reads_as_none() {
        assert_eq!(serialize_plugin_settings(&Map::new()).unwrap(), b"{}\n");
        assert_eq!(parse_plugin_settings(b"").unwrap(), Map::new());
        assert_eq!(parse_plugin_settings(b"# nothing\n").unwrap(), Map::new());
        assert_eq!(
            parse_plugin_settings("\u{feff}a: 1\n".as_bytes()).unwrap(),
            json!({"a": 1}).as_object().unwrap().clone()
        );
    }

    #[test]
    fn a_file_that_isnt_a_mapping_of_json_values_is_invalid() {
        for bytes in [
            &b"- a\n- b\n"[..],
            b"just text\n",
            b"a: [\n",
            b"\xff\xfe",
            b"? [a, b]\n: 1\n",
        ] {
            assert!(
                matches!(
                    parse_plugin_settings(bytes),
                    Err(PluginSettingsError::Invalid(_))
                ),
                "{:?}",
                String::from_utf8_lossy(bytes)
            );
        }
        assert_eq!(
            parse_plugin_settings(&vec![b' '; PLUGIN_SETTINGS_MAX_BYTES + 1]),
            Err(PluginSettingsError::TooLarge)
        );
        assert!(matches!(
            plugin_settings_from_json("[1]"),
            Err(PluginSettingsError::Invalid(_))
        ));
        let large = json!({ "a": "x".repeat(PLUGIN_SETTINGS_MAX_BYTES) });
        assert_eq!(
            serialize_plugin_settings(large.as_object().unwrap()),
            Err(PluginSettingsError::TooLarge)
        );
    }
}
