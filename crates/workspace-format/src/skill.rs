//! Agent Skills in `.agents/skills/<name>/SKILL.md`, the folder Claude
//! Code, Codex, Gemini CLI, OpenCode, Cursor and Pi share
//! (agentskills.io): the checks on a skill's frontmatter, the hash over
//! its files, and the list of skills turned on, which the kernel keeps in
//! the workspace's settings at `.noura/settings/noura.yaml` under
//! `skills` (docs/workspace-format/v1.md, Skills).

use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// The folder that holds the workspace's skills, one folder each.
pub const SKILLS_FOLDER: &str = ".agents/skills";

/// The file that names and describes a skill, in its folder.
pub const SKILL_FILE: &str = "SKILL.md";

/// The most characters a skill's name holds.
pub const MAX_NAME_CHARS: usize = 64;

/// The most characters a skill's description holds.
pub const MAX_DESCRIPTION_CHARS: usize = 1_024;

/// The kernel's settings file in the workspace, whose `skills` key holds
/// which skills are on. No plugin can take the ID `noura`, so none can
/// write it.
pub const KERNEL_SETTINGS_ID: &str = "noura";

/// The key of the kernel's settings that holds the skills list.
pub const SKILLS_KEY: &str = "skills";

/// The key derivation context of a skill's hash.
const HASH_CONTEXT: &str = "noura skill hash v1";

/// A skill's name and description, from its `SKILL.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillMeta {
    pub name: String,
    pub description: String,
}

/// Why a `SKILL.md` makes no skill: the field that fails, `frontmatter`,
/// `name` or `description`, and a code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillProblem {
    pub field: &'static str,
    /// `missing`, `invalid` or `folder_mismatch`.
    pub code: &'static str,
}

impl std::fmt::Display for SkillProblem {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.field, self.code)
    }
}

fn problem(field: &'static str, code: &'static str) -> SkillProblem {
    SkillProblem { field, code }
}

/// Whether `name` is a valid skill name: 1 to 64 lowercase ASCII letters,
/// digits and hyphens.
pub fn valid_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The skill the `SKILL.md` bytes in the folder `folder` hold. The file
/// opens with YAML frontmatter whose `name` is valid and matches the
/// folder, and whose `description` is text of 1 to 1,024 characters.
/// Other keys, such as `license` or `metadata`, are allowed and ignored.
pub fn parse_skill(folder: &str, bytes: &[u8]) -> Result<SkillMeta, SkillProblem> {
    let text = std::str::from_utf8(bytes).map_err(|_| problem("frontmatter", "invalid"))?;
    let text = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .replace("\r\n", "\n");
    let end = crate::frontmatter_end(&text).ok_or_else(|| problem("frontmatter", "missing"))?;
    let yaml = &text[4..end - "\n---\n".len() + 1];
    let fields: Value =
        serde_yaml_ng::from_str(yaml).map_err(|_| problem("frontmatter", "invalid"))?;
    let Value::Object(fields) = fields else {
        return Err(problem("frontmatter", "invalid"));
    };
    let name = match fields.get("name") {
        None | Some(Value::Null) => return Err(problem("name", "missing")),
        Some(Value::String(name)) if valid_skill_name(name) => name.clone(),
        Some(_) => return Err(problem("name", "invalid")),
    };
    if name != folder {
        return Err(problem("name", "folder_mismatch"));
    }
    let description = match fields.get("description") {
        None | Some(Value::Null) => return Err(problem("description", "missing")),
        Some(Value::String(text))
            if !text.trim().is_empty() && text.chars().count() <= MAX_DESCRIPTION_CHARS =>
        {
            text.trim().to_owned()
        }
        Some(_) => return Err(problem("description", "invalid")),
    };
    Ok(SkillMeta { name, description })
}

/// A skill's hash: BLAKE3's key derivation with the context
/// `noura skill hash v1` over each of its files in byte order of their
/// paths, each as its path relative to the skill's folder, with `/`
/// between folders, then its bytes, each preceded by its length as 8
/// big-endian bytes. 64 lowercase hex digits.
pub fn skill_hash<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> String {
    let mut sorted: Vec<(&str, &[u8])> = files.into_iter().collect();
    sorted.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
    let mut hasher = blake3::Hasher::new_derive_key(HASH_CONTEXT);
    for (path, bytes) in sorted {
        hasher.update(&(path.len() as u64).to_be_bytes());
        hasher.update(path.as_bytes());
        hasher.update(&(bytes.len() as u64).to_be_bytes());
        hasher.update(bytes);
    }
    hasher.finalize().to_hex().to_string()
}

/// The short form of a hash the Skills list shows: its first eight hex
/// digits in two groups of four, such as `a41f 09c2`.
pub fn short_hash(hash: &str) -> String {
    let start: String = hash.chars().take(8).collect();
    match start.len() {
        8 => format!("{} {}", &start[..4], &start[4..]),
        _ => start,
    }
}

/// One skill's entry in the list: whether it's on, and the hash its files
/// had when someone last turned it on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillState {
    pub on: bool,
    pub hash: Option<String>,
}

/// The skills list in the kernel's settings, by name. A name that isn't a
/// valid skill name, or an entry that isn't a mapping, is left out; a
/// value it can't read counts as off.
pub fn skill_states(settings: &Map<String, Value>) -> BTreeMap<String, SkillState> {
    let Some(Value::Object(skills)) = settings.get(SKILLS_KEY) else {
        return BTreeMap::new();
    };
    skills
        .iter()
        .filter(|(name, _)| valid_skill_name(name))
        .filter_map(|(name, entry)| {
            let entry = entry.as_object()?;
            Some((
                name.clone(),
                SkillState {
                    on: entry.get("on").and_then(Value::as_bool).unwrap_or(false),
                    hash: entry
                        .get("hash")
                        .and_then(Value::as_str)
                        .filter(|hash| {
                            hash.len() == 64
                                && hash.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
                        })
                        .map(str::to_owned),
                },
            ))
        })
        .collect()
}

/// `settings` with the skill `name` set to `state`. Other keys, and other
/// fields of the skill's entry, stay as they were.
pub fn with_skill_state(
    settings: &Map<String, Value>,
    name: &str,
    state: &SkillState,
) -> Map<String, Value> {
    let mut settings = settings.clone();
    let skills = settings
        .entry(SKILLS_KEY)
        .or_insert_with(|| Value::Object(Map::new()));
    if !skills.is_object() {
        *skills = Value::Object(Map::new());
    }
    let Value::Object(skills) = skills else {
        unreachable!("set to a mapping above");
    };
    let entry = skills
        .entry(name)
        .or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    if let Value::Object(entry) = entry {
        entry.insert("on".to_owned(), Value::Bool(state.on));
        match &state.hash {
            Some(hash) => entry.insert("hash".to_owned(), Value::String(hash.clone())),
            None => entry.remove("hash"),
        };
    }
    settings
}

/// Whether `path`, a workspace path, lies in the skills folder, where only
/// you and other apps write: Noura's model tools, plugins and the MCP
/// server refuse it. Letter case doesn't matter, so `.Agents/Skills` is
/// refused on a file system that ignores it too.
pub fn is_in_skills_folder(path: &str) -> bool {
    let lower = path.trim_start_matches("./").to_ascii_lowercase();
    lower == SKILLS_FOLDER || lower.starts_with(&format!("{SKILLS_FOLDER}/"))
}

/// The files operating systems leave in folders, which a skill's hash
/// leaves out and sync doesn't carry.
pub const LEFT_BY_SYSTEMS: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];

/// Whether sync carries the file at `path`, a workspace path: a file at any
/// depth in a folder of `.agents/skills`, spelled with that case, whose
/// name doesn't start with a dot, except the files [`LEFT_BY_SYSTEMS`].
/// These are the files a skill's hash covers, so a skill synced to another
/// device keeps its hash. Files directly in `.agents/skills`, its dot
/// folders and the rest of `.agents` stay out, as every other dot folder
/// does (docs/workspace-format/v1.md, Local metadata).
pub fn is_synced_skill_file(path: &str) -> bool {
    let Some(rest) = path
        .strip_prefix(SKILLS_FOLDER)
        .and_then(|rest| rest.strip_prefix('/'))
    else {
        return false;
    };
    let mut parts = rest.split('/');
    let Some(folder) = parts.next() else {
        return false;
    };
    let inside: Vec<&str> = parts.collect();
    let Some(name) = inside.last() else {
        return false;
    };
    !folder.is_empty()
        && !folder.starts_with('.')
        && inside.iter().all(|part| !part.is_empty())
        && !LEFT_BY_SYSTEMS.contains(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_fixture_holds() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/skills-v1.json"
        ))
        .unwrap();
        for case in fixture["skills"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let read = parse_skill(
                case["folder"].as_str().unwrap(),
                case["file"].as_str().unwrap().as_bytes(),
            );
            match (&case["error"], read) {
                (Value::Null, Ok(meta)) => {
                    assert_eq!(meta.name, case["skill"]["name"], "{name}");
                    assert_eq!(meta.description, case["skill"]["description"], "{name}");
                }
                (Value::String(error), Err(problem)) => {
                    assert_eq!(&problem.to_string(), error, "{name}");
                }
                (expected, read) => panic!("{name}: expected {expected}, read {read:?}"),
            }
        }
        for case in fixture["hashes"].as_array().unwrap() {
            let files: Vec<(String, String)> = case["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|file| {
                    (
                        file["path"].as_str().unwrap().to_owned(),
                        file["text"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            let hash = skill_hash(
                files
                    .iter()
                    .map(|(path, text)| (path.as_str(), text.as_bytes())),
            );
            assert_eq!(hash, case["hash"], "{}", case["name"]);
            assert_eq!(short_hash(&hash), case["short"], "{}", case["name"]);
        }
        for case in fixture["lists"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let settings =
                crate::parse_plugin_settings(case["yaml"].as_str().unwrap().as_bytes()).unwrap();
            let states: Value = skill_states(&settings)
                .into_iter()
                .map(|(skill, state)| {
                    (
                        skill,
                        serde_json::json!({ "on": state.on, "hash": state.hash }),
                    )
                })
                .collect::<Map<String, Value>>()
                .into();
            assert_eq!(states, case["states"], "{name}");
        }
        for case in fixture["writes"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let settings =
                crate::parse_plugin_settings(case["before"].as_str().unwrap().as_bytes()).unwrap();
            let state = SkillState {
                on: case["on"].as_bool().unwrap(),
                hash: case["hash"].as_str().map(str::to_owned),
            };
            let written = with_skill_state(&settings, case["skill"].as_str().unwrap(), &state);
            let bytes = crate::serialize_plugin_settings(&written).unwrap();
            assert_eq!(String::from_utf8(bytes).unwrap(), case["after"], "{name}");
        }
        for case in fixture["paths"].as_array().unwrap() {
            let path = case["path"].as_str().unwrap();
            assert_eq!(
                is_in_skills_folder(path),
                case["skills_folder"].as_bool().unwrap(),
                "{path}"
            );
        }
        for case in fixture["synced"].as_array().unwrap() {
            let path = case["path"].as_str().unwrap();
            assert_eq!(
                is_synced_skill_file(path),
                case["synced"].as_bool().unwrap(),
                "{path}"
            );
        }
    }

    #[test]
    fn a_change_to_any_file_changes_the_hash() {
        let base = skill_hash([("SKILL.md", &b"a"[..]), ("scripts/run.py", b"b")]);
        assert_ne!(
            base,
            skill_hash([("SKILL.md", &b"a"[..]), ("scripts/run.py", b"c")])
        );
        assert_ne!(
            base,
            skill_hash([("SKILL.md", &b"a"[..]), ("scripts/go.py", b"b")])
        );
        assert_ne!(base, skill_hash([("SKILL.md", &b"a"[..])]));
        // The order the files come in doesn't matter.
        assert_eq!(
            base,
            skill_hash([("scripts/run.py", &b"b"[..]), ("SKILL.md", b"a")])
        );
        // A path and its bytes can't trade places.
        assert_ne!(
            skill_hash([("ab", &b"c"[..])]),
            skill_hash([("a", &b"bc"[..])])
        );
    }
}
