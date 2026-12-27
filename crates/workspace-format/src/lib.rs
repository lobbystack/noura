//! Platform-independent parsing, validation, and canonical serialization for
//! Noura workspace files.
//!
//! This crate deliberately has no filesystem, database, runtime, or native
//! credential dependencies so the same durable format logic can run on native
//! clients and WebAssembly clients.

use std::{
    borrow::Cow,
    collections::BTreeMap,
    path::{Component, Path},
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod chat_files;
pub mod grants;
pub mod links;
pub mod merge;
pub mod merge_object;
mod object_type;
pub mod orb;
pub mod plan;
pub mod plugin_settings;
pub mod raw_text;
pub mod repeat_dates;
pub mod repeat_log;
pub mod run_log;
pub mod skill;
pub mod suggestions;
pub mod text_edit;
pub mod text_note;

pub use object_type::{
    ANY_TYPE, DeclaredLink, ObjectTypeRegistry, PropertyDeclaration, PropertyError, PropertyKind,
    PropertySchema, ReferenceTypes, RegistrationError,
};
pub use plugin_settings::{
    PERSON_NAME_MAX_CHARS, PLUGIN_SETTINGS_EXTENSION, PLUGIN_SETTINGS_FOLDER,
    PLUGIN_SETTINGS_MAX_BYTES, PluginSettingsError, is_in_plugin_settings_folder,
    is_person_settings_id, parse_plugin_settings, person_name, person_settings_id,
    plugin_of_settings_path, plugin_settings_file_name, plugin_settings_from_json,
    plugin_settings_path, plugin_settings_to_json, serialize_plugin_settings,
};

/// Canonical workspace-relative location of Noura's durable manifest.
pub const WORKSPACE_MANIFEST_PATH: &str = ".noura/workspace.yaml";

/// The `enabled_plugins` entries that name parts of the kernel rather
/// than plugins: `sync`, which turns sync on for the replica, and
/// `folders` and `notes`, which earlier versions of Noura listed for
/// modules the kernel now holds. Readers keep them, and no plugin may
/// take one as its ID.
pub const KERNEL_MODULE_IDS: [&str; 3] = ["folders", "notes", "sync"];

/// Whether the `enabled_plugins` entry `id` names a part of the kernel.
pub fn is_kernel_module_id(id: &str) -> bool {
    KERNEL_MODULE_IDS.contains(&id)
}

/// Errors produced while handling canonical workspace-format data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FormatError {
    #[error("The stable ID does not match the object type")]
    InvalidObjectId,
    #[error("Frontmatter could not be serialized")]
    ObjectSerialization,
    #[error(".noura/workspace.yaml is invalid")]
    InvalidManifest,
    #[error("The workspace ID must be a lowercase stable workspace ID")]
    InvalidWorkspaceId,
    #[error("Plugin identifiers use lowercase letters, digits, and hyphens")]
    InvalidPluginId,
    #[error("This workspace format version is not supported")]
    UnsupportedWorkspaceVersion,
    #[error(".noura/workspace.yaml could not be serialized")]
    ManifestSerialization,
}

/// Portable failures for a managed object destination path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManagedObjectPathError {
    Empty,
    Absolute,
    Unsafe,
    Reserved,
    UnsupportedExtension,
}

/// The canonical workspace manifest stored in `.noura/workspace.yaml`. A
/// workspace has no name of its own: it takes its folder's name. Decoding
/// ignores keys the manifest doesn't define, such as the `name` of earlier
/// builds, and serializing drops them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct WorkspaceManifest {
    pub id: String,
    pub format_version: u32,
    pub created: String,
    pub updated: String,
    pub enabled_plugins: Vec<String>,
    pub ignore: Vec<String>,
}

/// A managed Markdown object and its derived local metadata.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceObject {
    pub id: String,
    #[serde(rename = "type")]
    pub object_type: String,
    pub title: String,
    pub body: String,
    pub relative_path: String,
    pub revision: String,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub properties: BTreeMap<String, serde_json::Value>,
}

/// The result of parsing a Markdown file without reading it from a filesystem.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParsedMarkdown {
    Managed(WorkspaceObject),
    Unmanaged {
        title: String,
        body: String,
        frontmatter: Option<BTreeMap<String, serde_json::Value>>,
    },
    Malformed {
        title: String,
        body: String,
        error: String,
    },
}

/// Returns the content revision used for external-edit detection.
pub fn revision(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// `name` as a disk that ignores case compares it, so two names that open
/// one file have one key. It covers letters outside ASCII that fold into
/// it, such as `ſ` into `s`, and drops the characters without a shape that
/// some disks skip. Letters written as one character or as two still
/// differ: normalize names first when they may hold accents.
pub fn name_key(name: &str) -> String {
    name.chars()
        .filter(|ch| {
            !matches!(ch, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
        })
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether `path` is an instruction file an agent loads, or lies where
/// agents look for instructions: an `AGENTS.md` or `AGENTS.override.md` in
/// any folder, or anything in a `.agents` folder, in any letter case,
/// since a case-insensitive disk opens `agents.md` as `AGENTS.md`.
pub fn is_instruction_path(path: &str) -> bool {
    let path = name_key(path);
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    let name = parts.last().copied().unwrap_or_default();
    matches!(name, "agents.md" | "agents.override.md") || parts.contains(&".agents")
}

/// Validates the path policy shared by native and browser managed-object moves.
/// Filesystem-specific checks such as symlink traversal remain with the adapter.
/// Instruction files are reserved too: `AGENTS.md` files and the `.agents`
/// folder, skills included, hold instructions you write, so no plugin, model
/// tool or MCP client creates, moves or renames an object there.
pub fn validate_managed_object_path(path: &str) -> Result<(), ManagedObjectPathError> {
    if path.is_empty() {
        return Err(ManagedObjectPathError::Empty);
    }
    let value = Path::new(path);
    if value.is_absolute() {
        return Err(ManagedObjectPathError::Absolute);
    }
    for (index, component) in value.components().enumerate() {
        if !matches!(component, Component::Normal(_)) {
            return Err(ManagedObjectPathError::Unsafe);
        }
        if index == 0
            && matches!(
                component.as_os_str().to_str(),
                Some(".noura" | ".git" | "node_modules" | "target")
            )
        {
            return Err(ManagedObjectPathError::Reserved);
        }
    }
    if skill::is_in_skills_folder(path) || is_instruction_path(path) {
        return Err(ManagedObjectPathError::Reserved);
    }
    if value.extension().and_then(|value| value.to_str()) != Some("md") {
        return Err(ManagedObjectPathError::UnsupportedExtension);
    }
    Ok(())
}

/// Checks for a civil date (`YYYY-MM-DD`) or an RFC 3339 instant with an
/// explicit offset.
fn valid_date_value(value: &str) -> bool {
    is_civil_date(value) || is_instant(value)
}

/// Whether `value` is a date as the workspace format writes one:
/// `YYYY-MM-DD`, naming a day that exists.
pub fn is_civil_date(value: &str) -> bool {
    value.len() == 10
        && value.as_bytes().get(4) == Some(&b'-')
        && value.as_bytes().get(7) == Some(&b'-')
        && value.parse::<jiff::civil::Date>().is_ok()
}

/// Whether `value` is a date and time as the workspace format writes one:
/// an RFC 3339 instant with an explicit offset, such as
/// `2026-10-21T09:30:00-04:00`.
pub fn is_instant(value: &str) -> bool {
    (value.ends_with('Z')
        || value
            .as_bytes()
            .iter()
            .skip(10)
            .any(|byte| matches!(byte, b'+' | b'-')))
        && value.parse::<jiff::Timestamp>().is_ok()
}

/// The title of the file at `relative_path`: its file name without the
/// extension. A note, task or project is named by its file, and a heading
/// inside the file is ordinary text.
pub fn title_from_path(relative_path: &str) -> String {
    let name = relative_path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(relative_path);
    match name.rfind('.') {
        Some(dot) if dot > 0 => name[..dot].to_owned(),
        _ => name.to_owned(),
    }
}

/// The longest file name, in characters, that [`normalize_file_name`]
/// keeps.
pub const MAX_FILE_NAME_CHARS: usize = 200;

/// Turns a typed name into a file name that works on macOS, Windows and
/// Linux: no path separators, no characters macOS or Windows reject, no
/// leading dots (which would hide the file), no surrounding spaces, no
/// trailing dots (which Windows drops), and at most [`MAX_FILE_NAME_CHARS`]
/// characters. A name Windows keeps for a device, such as `CON` or `com1`,
/// gets an underscore after it. An empty result means the name had
/// nothing usable.
pub fn normalize_file_name(typed: &str) -> String {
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
    // Windows reads `CON` as the device even with an extension after it.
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

/// The path of the file at `relative_path` once it's named `name`, in the
/// same folder and with the same extension.
pub fn renamed_path(relative_path: &str, name: &str) -> String {
    let (folder, file) = match relative_path.rfind('/') {
        Some(slash) => (&relative_path[..=slash], &relative_path[slash + 1..]),
        None => ("", relative_path),
    };
    let extension = match file.rfind('.') {
        Some(dot) if dot > 0 => &file[dot..],
        _ => "",
    };
    format!("{folder}{name}{extension}")
}

/// Where the frontmatter of LF `text` ends: the byte offset just past its
/// closing `---` line, or `None` when the text has no complete frontmatter.
/// A leading byte-order mark must already be gone.
pub fn frontmatter_end(text: &str) -> Option<usize> {
    if !text.starts_with("---\n") {
        return None;
    }
    text[4..]
        .find("\n---\n")
        .map(|index| index + 4 + "\n---\n".len())
}

/// Where the body of a Markdown file's LF `text` starts, as a byte offset
/// into `text`: past a leading byte-order mark and past the frontmatter
/// that [`frontmatter_end`] finds. `0`, or `3` after a byte-order mark,
/// when the text has no complete frontmatter. Pass the text as
/// [`raw_text::split_raw_bytes`] gives it, with LF for each CRLF: a line
/// such as `---\r\n` that remains there ended `\r\r\n` on disk, and it
/// closes no frontmatter for [`parse_markdown`] either.
pub fn body_start(text: &str) -> usize {
    let bom = if text.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    frontmatter_end(&text[bom..]).map_or(bom, |end| bom + end)
}

/// The `type` a Markdown file's frontmatter declares, read line by line
/// so it holds even when the rest of the frontmatter is malformed YAML:
/// the first unindented `type:` line before the closing `---`, without
/// quotes or a trailing comment. A file whose frontmatter never closes still counts, so a
/// broken Orb file reads as an Orb.
pub fn declared_type(bytes: &[u8]) -> Option<String> {
    declared_property(bytes, "type")
}

/// The value of the top-level frontmatter property `key`, read line by
/// line as [`declared_type`] reads `type`.
pub fn declared_property(bytes: &[u8], key: &str) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return None;
    }
    for line in lines {
        let line = line.trim_end_matches('\r');
        if line.trim_end() == "---" {
            return None;
        }
        if let Some(value) = line
            .strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(':'))
        {
            let value = value.split(" #").next().unwrap_or_default().trim();
            let value = value.trim_matches(|ch| ch == '"' || ch == '\'');
            return (!value.is_empty()).then(|| value.to_owned());
        }
    }
    None
}

/// Reads a run of carriage returns right before a line feed as one line
/// break, for the body. Reading only CRLF as LF would leave `\r\n` of a
/// `\r\r\n` in the body. The serializer writes that back as it is, and the
/// next read would drop one more carriage return, so the bytes would change
/// on every write. The frontmatter still reads only CRLF as LF, so no file
/// moves between managed, malformed and unmanaged.
fn single_line_breaks(text: &str) -> Cow<'_, str> {
    if !text.contains("\r\n") {
        return Cow::Borrowed(text);
    }
    let mut normalized = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        match line.strip_suffix('\n') {
            Some(content) => {
                normalized.push_str(content.trim_end_matches('\r'));
                normalized.push('\n');
            }
            None => normalized.push_str(line),
        }
    }
    Cow::Owned(normalized)
}

/// Parses a Markdown file without relying on a local filesystem or runtime.
pub fn parse_markdown(relative_path: &str, bytes: &[u8]) -> ParsedMarkdown {
    let title = title_from_path(relative_path);
    let Ok(text) = std::str::from_utf8(bytes) else {
        return ParsedMarkdown::Malformed {
            title,
            body: String::new(),
            error: "The file is not UTF-8".into(),
        };
    };
    // A byte-order mark isn't part of the text. Writers keep it.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = if text.contains("\r\n") {
        Cow::Owned(text.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(text)
    };
    let text = text.as_ref();
    if !text.starts_with("---\n") {
        return ParsedMarkdown::Unmanaged {
            title,
            body: single_line_breaks(text).into_owned(),
            frontmatter: None,
        };
    }
    let Some(end) = frontmatter_end(text) else {
        return ParsedMarkdown::Malformed {
            title,
            body: single_line_breaks(text).into_owned(),
            error: "Frontmatter has no closing delimiter".into(),
        };
    };
    // The line break before the closing delimiter ends the last YAML line.
    // Without it, a block scalar written last would lose its final line break.
    let yaml = &text[4..end - "---\n".len()];
    let body = single_line_breaks(&text[end..]).into_owned();
    let properties: BTreeMap<String, serde_json::Value> = match serde_yaml_ng::from_str(yaml) {
        Ok(properties) => properties,
        Err(error) => {
            return ParsedMarkdown::Malformed {
                title,
                body,
                error: format!("Invalid YAML frontmatter: {error}"),
            };
        }
    };
    let Some(id) = properties
        .get("id")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
    else {
        return ParsedMarkdown::Unmanaged {
            title,
            body,
            frontmatter: Some(properties),
        };
    };
    let Some(object_type) = properties
        .get("type")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
    else {
        return ParsedMarkdown::Malformed {
            title,
            body,
            error: "Managed frontmatter requires a string type".into(),
        };
    };
    if !valid_object_id(&id, &object_type) {
        return ParsedMarkdown::Malformed {
            title,
            body,
            error: "The stable ID does not match the object type".into(),
        };
    }
    let created = properties
        .get("created")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let updated = properties
        .get("updated")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    let mut custom_properties = properties;
    for key in ["id", "type", "created", "updated"] {
        custom_properties.remove(key);
    }
    ParsedMarkdown::Managed(WorkspaceObject {
        id,
        object_type,
        title,
        body,
        relative_path: relative_path.to_owned(),
        revision: revision(bytes),
        created,
        updated,
        properties: custom_properties,
    })
}

/// Serializes a managed object using the deterministic workspace
/// representation: `id` and `type`, every property sorted by key, then
/// `created` and `updated`. A type a plugin registers takes the order its
/// schema declares through [`ObjectTypeRegistry::serialize`].
pub fn serialize_object(object: &WorkspaceObject) -> Result<Vec<u8>, FormatError> {
    serialize_envelope(object, &[])
}

/// Serializes `object` over `existing`, the bytes its file holds now. The
/// frontmatter and the body each keep their bytes when they didn't change,
/// and the file keeps its byte-order mark, the ending of each line nobody
/// changed, and its final line break or the lack of one. A `created` or
/// `updated` that isn't a string keeps its value unless `object` has one. A
/// file that isn't managed yet gets [`serialize_object`]'s text with its own
/// byte-order mark and line endings.
pub fn serialize_object_over(
    existing: &[u8],
    object: &WorkspaceObject,
) -> Result<Vec<u8>, FormatError> {
    rewrite_envelope(existing, object, &[])
}

pub(crate) fn rewrite_envelope(
    existing: &[u8],
    object: &WorkspaceObject,
    leading: &[&str],
) -> Result<Vec<u8>, FormatError> {
    let Ok((text, layout)) = raw_text::split_raw_bytes(existing) else {
        return serialize_envelope(object, leading);
    };
    let (ParsedMarkdown::Managed(current), Some(end)) = (
        parse_markdown(&object.relative_path, existing),
        frontmatter_end(&text),
    ) else {
        // A file becoming managed, as when it's adopted, keeps its
        // byte-order mark and the endings of the lines it already had.
        let written = serialize_envelope(object, leading)?;
        let written = String::from_utf8(written).map_err(|_| FormatError::ObjectSerialization)?;
        return Ok(raw_text::compose_raw_bytes(&written, &layout));
    };
    let same_envelope = current.id == object.id
        && current.object_type == object.object_type
        && current.created == object.created
        && current.updated == object.updated
        && current.properties == object.properties;
    let mut next = if same_envelope {
        text[..end].to_owned()
    } else {
        envelope_frontmatter(object, leading, &unread_timestamps(&text[..end]))?
    };
    if current.body == object.body {
        next.push_str(&text[end..]);
    } else {
        next.push_str(&object.body);
    }
    Ok(raw_text::compose_raw_bytes(&next, &layout))
}

/// The `created` and `updated` of `frontmatter`, delimiters included, that
/// [`parse_markdown`] leaves out since they aren't strings. A null counts,
/// as the key someone wrote.
fn unread_timestamps(frontmatter: &str) -> BTreeMap<String, serde_json::Value> {
    let yaml = &frontmatter["---\n".len()..frontmatter.len() - "---\n".len()];
    let mut values: BTreeMap<String, serde_json::Value> =
        serde_yaml_ng::from_str(yaml).unwrap_or_default();
    values.retain(|key, value| matches!(key.as_str(), "created" | "updated") && !value.is_string());
    values
}

/// Writes the managed-object envelope: `id` and `type`, the `leading`
/// properties in that order, the other properties sorted by key, `created`
/// and `updated`, then the body as it is. The title is the file's name, so
/// no heading is written.
fn serialize_envelope(object: &WorkspaceObject, leading: &[&str]) -> Result<Vec<u8>, FormatError> {
    let mut result = envelope_frontmatter(object, leading, &BTreeMap::new())?;
    result.push_str(&object.body);
    Ok(result.into_bytes())
}

/// The frontmatter block of the managed-object envelope, closing `---`
/// line included. A `created` or `updated` the object doesn't have takes its
/// value from `unread`, what the file holds there already.
fn envelope_frontmatter(
    object: &WorkspaceObject,
    leading: &[&str],
    unread: &BTreeMap<String, serde_json::Value>,
) -> Result<String, FormatError> {
    if !valid_object_id(&object.id, &object.object_type) {
        return Err(FormatError::InvalidObjectId);
    }
    let mut entries = vec![
        ("id", serde_json::Value::String(object.id.clone())),
        (
            "type",
            serde_json::Value::String(object.object_type.clone()),
        ),
    ];
    for key in leading {
        if let Some(value) = object.properties.get(*key) {
            entries.push((key, value.clone()));
        }
    }
    for (key, value) in &object.properties {
        if !is_managed_property(key) && !leading.contains(&key.as_str()) {
            entries.push((key, value.clone()));
        }
    }
    for (key, time) in [("created", &object.created), ("updated", &object.updated)] {
        let read = time.clone().map(serde_json::Value::String);
        if let Some(value) = read.or_else(|| unread.get(key).cloned()) {
            entries.push((key, value));
        }
    }
    let yaml = frontmatter_yaml(&entries)?;
    Ok(format!("---\n{yaml}---\n"))
}

/// Writes `entries` as a frontmatter block, in order, with its closing
/// `---` line, as the managed-object envelope writes its own. Chats keep a
/// key order of their own and write their frontmatter with this.
pub fn frontmatter_block(entries: &[(&str, serde_json::Value)]) -> Result<String, FormatError> {
    Ok(format!("---\n{}---\n", frontmatter_yaml(entries)?))
}

/// Writes frontmatter entries as a YAML mapping, in order, as libyaml writes
/// it, with one exception.
///
/// YAML 1.1 readers such as libyaml read U+2028 and U+2029 as line breaks.
/// libyaml writes them raw, and it writes a multi-line string as a literal
/// block. When the last value it writes is a literal block that ends in one
/// of them, its output ends without a line feed and the closing `---` loses
/// its line. Only then is that last string written double-quoted. Every
/// other value keeps libyaml's bytes. libyaml doesn't let a caller pick a
/// scalar style, so it writes the mapping again with an empty string in that
/// place, which ends its output as `''`, and the quoted string replaces it.
fn frontmatter_yaml(entries: &[(&str, serde_json::Value)]) -> Result<String, FormatError> {
    let mut mapping = serde_yaml_ng::Mapping::with_capacity(entries.len());
    for (key, value) in entries {
        let mut value =
            serde_yaml_ng::to_value(value).map_err(|_| FormatError::ObjectSerialization)?;
        sort_nested_keys(&mut value);
        mapping.insert(serde_yaml_ng::Value::String((*key).to_owned()), value);
    }
    let mut mapping = serde_yaml_ng::Value::Mapping(mapping);
    let yaml = serde_yaml_ng::to_string(&mapping).map_err(|_| FormatError::ObjectSerialization)?;
    if yaml.ends_with('\n') {
        return Ok(yaml);
    }
    let last = last_string(&mut mapping).ok_or(FormatError::ObjectSerialization)?;
    let text = std::mem::take(last);
    let yaml = serde_yaml_ng::to_string(&mapping).map_err(|_| FormatError::ObjectSerialization)?;
    let before = yaml
        .strip_suffix("''\n")
        .ok_or(FormatError::ObjectSerialization)?;
    Ok(format!("{before}{}\n", double_quoted(&text)))
}

/// Sorts every mapping inside `value` by key, so a nested mapping's bytes
/// don't depend on how `serde_json` keeps its maps. A dependency that turns
/// on `preserve_order` would otherwise change them for the whole program.
fn sort_nested_keys(value: &mut serde_yaml_ng::Value) {
    match value {
        serde_yaml_ng::Value::Sequence(items) => items.iter_mut().for_each(sort_nested_keys),
        serde_yaml_ng::Value::Mapping(map) => {
            let mut entries: Vec<_> = std::mem::take(map).into_iter().collect();
            entries.sort_by(|(a, _), (b, _)| a.as_str().cmp(&b.as_str()));
            for (key, mut value) in entries {
                sort_nested_keys(&mut value);
                map.insert(key, value);
            }
        }
        _ => {}
    }
}

/// The last scalar libyaml writes for `value`, when it's a string. A mapping
/// writes each key before its value, so its last scalar is a value.
fn last_string(value: &mut serde_yaml_ng::Value) -> Option<&mut String> {
    match value {
        serde_yaml_ng::Value::String(text) => Some(text),
        serde_yaml_ng::Value::Sequence(items) => items.last_mut().and_then(last_string),
        serde_yaml_ng::Value::Mapping(map) => map.values_mut().last().and_then(last_string),
        _ => None,
    }
}

/// Writes `text` as a double-quoted YAML scalar, escaping exactly what
/// libyaml escapes: characters outside YAML's printable set, the byte order
/// mark, line breaks, `"` and `\`.
fn double_quoted(text: &str) -> String {
    use std::fmt::Write as _;

    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '\0' => quoted.push_str("\\0"),
            '\u{7}' => quoted.push_str("\\a"),
            '\u{8}' => quoted.push_str("\\b"),
            '\t' => quoted.push_str("\\t"),
            '\n' => quoted.push_str("\\n"),
            '\u{b}' => quoted.push_str("\\v"),
            '\u{c}' => quoted.push_str("\\f"),
            '\r' => quoted.push_str("\\r"),
            '\u{1b}' => quoted.push_str("\\e"),
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\u{85}' => quoted.push_str("\\N"),
            '\u{2028}' => quoted.push_str("\\L"),
            '\u{2029}' => quoted.push_str("\\P"),
            '\u{feff}' => quoted.push_str("\\uFEFF"),
            ' '..='~' | '\u{a0}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'.. => {
                quoted.push(character);
            }
            _ => {
                let code = u32::from(character);
                // Writing to a String can't fail.
                let _ = match code {
                    ..=0xff => write!(quoted, "\\x{code:02X}"),
                    0x100..=0xffff => write!(quoted, "\\u{code:04X}"),
                    _ => write!(quoted, "\\U{code:08X}"),
                };
            }
        }
    }
    quoted.push('"');
    quoted
}

/// Decodes a manifest document without applying semantic validation.
pub fn decode_workspace_manifest(bytes: &[u8]) -> Result<WorkspaceManifest, FormatError> {
    serde_yaml_ng::from_slice(bytes).map_err(|_| FormatError::InvalidManifest)
}

/// Checks the platform-independent invariants of a workspace manifest.
pub fn validate_workspace_manifest(manifest: &WorkspaceManifest) -> Result<(), FormatError> {
    if !valid_object_id(&manifest.id, "workspace") {
        return Err(FormatError::InvalidWorkspaceId);
    }
    if manifest
        .enabled_plugins
        .iter()
        .any(|id| !valid_plugin_id(id))
    {
        return Err(FormatError::InvalidPluginId);
    }
    Ok(())
}

/// Parses and canonicalizes a manifest for a portable workspace client.
pub fn parse_workspace_manifest(bytes: &[u8]) -> Result<WorkspaceManifest, FormatError> {
    let mut manifest = decode_workspace_manifest(bytes)?;
    validate_workspace_manifest(&manifest)?;
    if manifest.format_version != 1 {
        return Err(FormatError::UnsupportedWorkspaceVersion);
    }
    normalize_workspace_manifest(&mut manifest);
    Ok(manifest)
}

/// Canonicalizes fields whose order and duplicate values are insignificant.
pub fn normalize_workspace_manifest(manifest: &mut WorkspaceManifest) {
    manifest.enabled_plugins.sort();
    manifest.enabled_plugins.dedup();
}

/// Serializes a manifest with the existing canonical YAML serializer.
pub fn serialize_workspace_manifest(manifest: &WorkspaceManifest) -> Result<String, FormatError> {
    serde_yaml_ng::to_string(manifest).map_err(|_| FormatError::ManifestSerialization)
}

/// The marker file of a restricted folder. Scanners leave it out of the
/// workspace's objects, and encrypted sync alone reads and writes it.
pub const DOMAIN_MARKER: &str = ".noura-domain";

/// The names a restricted folder's marker goes by: its own, and those of an
/// iCloud placeholder of one, which counts as the marker.
pub const DOMAIN_MARKERS: [&str; 3] = [
    DOMAIN_MARKER,
    ".noura-domain.icloud",
    "..noura-domain.icloud",
];

/// Whether a file named `name` is one of [`DOMAIN_MARKERS`].
pub fn is_domain_marker(name: &str) -> bool {
    DOMAIN_MARKERS.contains(&name)
}

/// Checks whether an ID has the stable prefix and lowercase ULID required by the format.
pub fn valid_object_id(id: &str, object_type: &str) -> bool {
    if !valid_object_type(object_type) {
        return false;
    }
    let Some(value) = id.strip_prefix(&format!("{object_type}_")) else {
        return false;
    };
    value.len() == 26 && value == value.to_ascii_lowercase() && value.parse::<ulid::Ulid>().is_ok()
}

/// Returns the canonical initial file location for a managed object: a
/// file named after its title, since the title is the file name, in a
/// folder named after its type, as `Recipes/<title>.md`. A caller that wants
/// another layout passes its own path. The filesystem adapter picks another
/// name when this one is taken, and keeps an existing folder whose name
/// differs only in case, such as `recipes/`.
pub fn default_managed_object_path(object_type: &str, title: &str) -> String {
    let name = normalize_file_name(title);
    let name = if name.is_empty() { "Untitled" } else { &name };
    format!("{}/{name}.md", type_folder(object_type))
}

/// The folder Noura creates for a type's new objects: the type's name in
/// the plural, starting with a capital letter, as `Notes` for `note` and
/// `Tasks` for `task`.
pub fn type_folder(object_type: &str) -> String {
    let mut letters = object_type.chars();
    match letters.next() {
        Some(first) => format!("{}{}s", first.to_uppercase(), letters.as_str()),
        None => String::new(),
    }
}

fn is_managed_property(key: &str) -> bool {
    matches!(key, "id" | "type" | "created" | "updated")
}

/// Checks whether an object type is valid in a stable ID prefix.
pub fn valid_object_type(value: &str) -> bool {
    value.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && value
            .bytes()
            .skip(1)
            .all(|byte| byte.is_ascii_lowercase() || byte == b'-')
}

/// Whether `value` is a valid plugin or connector ID (`[a-z][a-z0-9-]*`, at most 64 chars).
pub fn valid_plugin_id(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|character| character.is_ascii_lowercase())
        && value.len() <= 64
        && value.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[test]
    fn managed_markdown_round_trips_deterministically() {
        let object = WorkspaceObject {
            id: "note_01j00000000000000000000000".into(),
            object_type: "note".into(),
            title: "Example".into(),
            body: "Body".into(),
            relative_path: "notes/example.md".into(),
            revision: String::new(),
            created: Some("2026-08-27T12:00:00Z".into()),
            updated: Some("2026-08-27T12:00:00Z".into()),
            properties: BTreeMap::from([("custom".into(), serde_json::json!("kept"))]),
        };
        let first = serialize_object(&object).unwrap();
        let ParsedMarkdown::Managed(parsed) = parse_markdown(&object.relative_path, &first) else {
            panic!("managed object expected")
        };
        let second = serialize_object(&parsed).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn managed_bodies_are_written_as_they_are() {
        let object = |body: &str| WorkspaceObject {
            id: "note_01j00000000000000000000000".into(),
            object_type: "note".into(),
            title: "Example".into(),
            body: body.into(),
            relative_path: "notes/example.md".into(),
            revision: String::new(),
            created: Some("2026-08-27T12:00:00Z".into()),
            updated: Some("2026-08-27T12:00:00Z".into()),
            properties: BTreeMap::new(),
        };
        let body_after_round_trip = |body: &str| {
            let bytes = serialize_object(&object(body)).unwrap();
            let ParsedMarkdown::Managed(parsed) = parse_markdown("notes/example.md", &bytes) else {
                panic!("managed object expected")
            };
            parsed.body
        };
        // A trailing space, or two for a Markdown line break, survives a save.
        assert_eq!(body_after_round_trip("Typing "), "Typing ");
        assert_eq!(body_after_round_trip("Line  \nnext"), "Line  \nnext");
        // Line breaks at the end, or none, stay as they are.
        assert_eq!(body_after_round_trip("Text\n\n"), "Text\n\n");
        let bytes = serialize_object(&object("Text")).unwrap();
        assert!(bytes.ends_with(b"---\nText"));
        assert_eq!(body_after_round_trip("  \n"), "  \n");
    }

    fn note(relative_path: &str, body: &str) -> WorkspaceObject {
        WorkspaceObject {
            id: "note_01j00000000000000000000000".into(),
            object_type: "note".into(),
            title: String::new(),
            body: body.into(),
            relative_path: relative_path.into(),
            revision: String::new(),
            created: Some("2026-08-27T12:00:00Z".into()),
            updated: Some("2026-08-27T12:00:00Z".into()),
            properties: BTreeMap::from([("custom".into(), serde_json::json!("kept"))]),
        }
    }

    #[test]
    fn a_title_is_the_file_name_and_a_heading_is_body_text() {
        let bytes = b"---\nid: note_01j00000000000000000000000\ntype: note\n---\n# Agenda\n\nBody";
        let ParsedMarkdown::Managed(object) = parse_markdown("notes/Team sync.v2.md", bytes) else {
            panic!("managed object expected")
        };
        assert_eq!(object.title, "Team sync.v2");
        assert_eq!(object.body, "# Agenda\n\nBody");
        let ParsedMarkdown::Unmanaged { title, body, .. } =
            parse_markdown("Plain.md", b"# Heading\nText")
        else {
            panic!("unmanaged file expected")
        };
        assert_eq!(
            (title.as_str(), body.as_str()),
            ("Plain", "# Heading\nText")
        );
    }

    #[test]
    fn serialization_writes_no_heading_and_the_body_as_given() {
        let mut object = note("notes/Plan.md", "Body without a final newline");
        object.title = "Ignored title".into();
        let bytes = String::from_utf8(serialize_object(&object).unwrap()).unwrap();
        assert_eq!(
            bytes,
            "---\nid: note_01j00000000000000000000000\ntype: note\ncustom: kept\n\
             created: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\n---\n\
             Body without a final newline"
        );
        assert!(!bytes.contains("# "));
    }

    #[test]
    fn a_byte_order_mark_before_the_frontmatter_keeps_a_file_managed() {
        let bytes = b"\xEF\xBB\xBF---\r\nid: note_01j00000000000000000000000\r\ntype: note\r\n---\r\nBody\r\n";
        let ParsedMarkdown::Managed(object) = parse_markdown("Note.md", bytes) else {
            panic!("managed object expected")
        };
        assert_eq!(object.body, "Body\n");
        assert_eq!(object.revision, revision(bytes));
    }

    #[test]
    fn a_rewrite_keeps_the_body_bytes_line_endings_bom_and_final_newline() {
        let existing = "\u{feff}---\r\nid: note_01j00000000000000000000000\r\ntype: note\r\n\
            custom: kept\r\ncreated: 2026-08-27T12:00:00Z\r\nupdated: 2026-08-27T12:00:00Z\r\n\
            ---\r\n\r\n# Heading\r\nLine\nmixed\r\nno final newline";
        let ParsedMarkdown::Managed(mut object) = parse_markdown("Note.md", existing.as_bytes())
        else {
            panic!("managed object expected")
        };
        object
            .properties
            .insert("status".into(), serde_json::json!("done"));
        let written =
            String::from_utf8(serialize_object_over(existing.as_bytes(), &object).unwrap())
                .unwrap();
        assert_eq!(
            written,
            "\u{feff}---\r\nid: note_01j00000000000000000000000\r\ntype: note\r\n\
             custom: kept\r\nstatus: done\r\ncreated: 2026-08-27T12:00:00Z\r\n\
             updated: 2026-08-27T12:00:00Z\r\n---\r\n\r\n# Heading\r\nLine\nmixed\r\n\
             no final newline"
        );
    }

    #[test]
    fn a_rewrite_keeps_unchanged_frontmatter_bytes_and_changes_only_the_body() {
        let existing = "---\nid: note_01j00000000000000000000000\ntype: note\n\
            custom:   'hand written'   # a comment\n---\nOld body\r\nkept line\r\n";
        let ParsedMarkdown::Managed(mut object) = parse_markdown("Note.md", existing.as_bytes())
        else {
            panic!("managed object expected")
        };
        object.body = "New body\nkept line\n".into();
        let written =
            String::from_utf8(serialize_object_over(existing.as_bytes(), &object).unwrap())
                .unwrap();
        assert_eq!(
            written,
            "---\nid: note_01j00000000000000000000000\ntype: note\n\
             custom:   'hand written'   # a comment\n---\nNew body\r\nkept line\r\n"
        );
        // Nothing changed: the bytes stay as they are.
        let ParsedMarkdown::Managed(unchanged) = parse_markdown("Note.md", existing.as_bytes())
        else {
            panic!("managed object expected")
        };
        assert_eq!(
            serialize_object_over(existing.as_bytes(), &unchanged).unwrap(),
            existing.as_bytes()
        );
    }

    #[test]
    fn file_names_lose_separators_reserved_characters_leading_dots_and_spaces() {
        assert_eq!(normalize_file_name("  ..My/plan: v2?  "), "Myplan v2");
        assert_eq!(
            normalize_file_name("a\\b*c\"d<e>f|g\u{7}h\u{7f}"),
            "abcdefgh"
        );
        assert_eq!(normalize_file_name(" . . "), "");
        let long = "é".repeat(250);
        assert_eq!(normalize_file_name(&long).chars().count(), 200);
        assert_eq!(
            normalize_file_name(&format!("{} b", "a".repeat(199))),
            "a".repeat(199)
        );
        assert_eq!(
            normalize_file_name(&format!("{}. b", "a".repeat(198))),
            "a".repeat(198)
        );
    }

    #[test]
    fn file_names_lose_trailing_dots_and_dodge_windows_device_names() {
        assert_eq!(normalize_file_name("Plan."), "Plan");
        assert_eq!(normalize_file_name("Plan . . "), "Plan");
        assert_eq!(normalize_file_name("v1.2"), "v1.2");
        assert_eq!(normalize_file_name("CON"), "CON_");
        assert_eq!(normalize_file_name("nul"), "nul_");
        assert_eq!(normalize_file_name("Com1"), "Com1_");
        assert_eq!(normalize_file_name("lpt9.backup"), "lpt9_.backup");
        assert_eq!(normalize_file_name("con ."), "con_");
        assert_eq!(normalize_file_name("COM0"), "COM0");
        assert_eq!(normalize_file_name("CONSOLE"), "CONSOLE");
        assert_eq!(normalize_file_name("Auxiliary"), "Auxiliary");
        assert_eq!(
            default_managed_object_path("recipe", "Plan."),
            "Recipes/Plan.md"
        );
    }

    #[test]
    fn new_objects_are_named_after_their_title() {
        assert_eq!(
            default_managed_object_path("note", " Team: sync "),
            "Notes/Team sync.md"
        );
        // Every type gets a folder named after it, projects too: the
        // Projects plugin picks a folder of each project's own.
        assert_eq!(
            default_managed_object_path("project", "Launch"),
            "Projects/Launch.md"
        );
        assert_eq!(
            default_managed_object_path("task", "///"),
            "Tasks/Untitled.md"
        );
    }

    #[test]
    fn malformed_frontmatter_is_not_managed() {
        let ParsedMarkdown::Malformed { error, .. } =
            parse_markdown("bad.md", b"---\nid: [\n---\n# Bad")
        else {
            panic!("malformed frontmatter expected");
        };
        assert!(error.starts_with("Invalid YAML frontmatter:"));
    }

    #[test]
    fn crlf_frontmatter_is_parsed_as_managed() {
        let bytes = "---\r\nid: note_01j00000000000000000000000\r\ntype: note\r\n---\r\n# Title\r\n\r\nBody\r\n";
        let ParsedMarkdown::Managed(object) = parse_markdown("note.md", bytes.as_bytes()) else {
            panic!("CRLF frontmatter should be managed");
        };
        assert_eq!(object.title, "note");
        assert_eq!(object.body, "# Title\n\nBody\n");
    }

    #[derive(Deserialize)]
    struct Fixtures {
        manifest: Vec<Fixture>,
        object_id: Vec<ObjectIdFixture>,
        object_body: Vec<ObjectBodyFixture>,
        titles: Vec<TitleFixture>,
        file_names: Vec<FileNameFixture>,
        default_paths: Vec<DefaultPathFixture>,
        rewrites: Vec<RewriteFixture>,
        domain_markers: Vec<DomainMarkerFixture>,
    }

    #[derive(Deserialize)]
    struct DomainMarkerFixture {
        name: String,
        file: String,
        marker: bool,
    }

    #[derive(Deserialize)]
    struct TitleFixture {
        name: String,
        path: String,
        markdown: String,
        title: String,
        body: String,
    }

    #[derive(Deserialize)]
    struct DefaultPathFixture {
        name: String,
        #[serde(rename = "type")]
        object_type: String,
        title: String,
        path: String,
    }

    #[derive(Deserialize)]
    struct FileNameFixture {
        typed: String,
        name: String,
    }

    #[derive(Deserialize)]
    struct RewriteFixture {
        name: String,
        path: String,
        existing: String,
        #[serde(default)]
        set_properties: BTreeMap<String, serde_json::Value>,
        set_updated: Option<String>,
        body: Option<String>,
        expected: String,
    }

    fn conformance() -> Fixtures {
        serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/conformance-v1.json"
        ))
        .unwrap()
    }

    #[test]
    fn domain_markers_match_the_shared_fixtures() {
        for fixture in conformance().domain_markers {
            assert_eq!(
                is_domain_marker(&fixture.file),
                fixture.marker,
                "{}",
                fixture.name
            );
        }
    }

    #[test]
    fn new_objects_go_in_capitalized_folders_as_the_shared_fixtures_say() {
        for fixture in conformance().default_paths {
            assert_eq!(
                default_managed_object_path(&fixture.object_type, &fixture.title),
                fixture.path,
                "{}",
                fixture.name
            );
        }
    }

    #[test]
    fn titles_come_from_file_names_as_the_shared_fixtures_say() {
        for fixture in conformance().titles {
            let (title, body) = match parse_markdown(&fixture.path, fixture.markdown.as_bytes()) {
                ParsedMarkdown::Managed(object) => (object.title, object.body),
                ParsedMarkdown::Unmanaged { title, body, .. } => (title, body),
                ParsedMarkdown::Malformed { error, .. } => panic!("{}: {error}", fixture.name),
            };
            assert_eq!(
                (title, body),
                (fixture.title, fixture.body),
                "{}",
                fixture.name
            );
        }
    }

    #[test]
    fn typed_names_become_file_names_as_the_shared_fixtures_say() {
        for fixture in conformance().file_names {
            assert_eq!(
                normalize_file_name(&fixture.typed),
                fixture.name,
                "{:?}",
                fixture.typed
            );
        }
    }

    #[test]
    fn rewrites_keep_bytes_as_the_shared_fixtures_say() {
        for fixture in conformance().rewrites {
            let ParsedMarkdown::Managed(mut object) =
                parse_markdown(&fixture.path, fixture.existing.as_bytes())
            else {
                panic!("{}: managed object expected", fixture.name)
            };
            object.properties.extend(fixture.set_properties);
            if fixture.set_updated.is_some() {
                object.updated = fixture.set_updated;
            }
            if let Some(body) = fixture.body {
                object.body = body;
            }
            let written = serialize_object_over(fixture.existing.as_bytes(), &object).unwrap();
            assert_eq!(
                String::from_utf8(written).unwrap(),
                fixture.expected,
                "{}",
                fixture.name
            );
        }
    }

    #[derive(Deserialize)]
    struct ObjectBodyFixture {
        name: String,
        body: String,
        expected_body: String,
        file_ends_with: String,
    }

    #[derive(Deserialize)]
    struct Fixture {
        valid: bool,
        value: serde_json::Value,
    }

    #[derive(Deserialize)]
    struct ObjectIdFixture {
        valid: bool,
        value: String,
    }

    #[test]
    fn portable_validation_matches_shared_conformance_fixtures() {
        let fixtures: Fixtures = serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/conformance-v1.json"
        ))
        .unwrap();
        let manifests_match = fixtures.manifest.into_iter().all(|fixture| {
            serde_json::from_value::<WorkspaceManifest>(fixture.value)
                .ok()
                .is_some_and(|manifest| validate_workspace_manifest(&manifest).is_ok())
                == fixture.valid
        });
        let object_ids_match = fixtures
            .object_id
            .into_iter()
            .all(|fixture| valid_object_id(&fixture.value, "note") == fixture.valid);
        assert!(manifests_match && object_ids_match);
    }

    #[test]
    fn object_bodies_round_trip_as_the_shared_fixtures_say() {
        let fixtures: Fixtures = serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/conformance-v1.json"
        ))
        .unwrap();
        for fixture in fixtures.object_body {
            let object = WorkspaceObject {
                id: "note_01j00000000000000000000000".into(),
                object_type: "note".into(),
                title: "Example".into(),
                body: fixture.body,
                relative_path: "notes/example.md".into(),
                revision: String::new(),
                created: Some("2026-08-27T12:00:00Z".into()),
                updated: Some("2026-08-27T12:00:00Z".into()),
                properties: BTreeMap::new(),
            };
            let bytes = serialize_object(&object).unwrap();
            let text = String::from_utf8(bytes.clone()).unwrap();
            assert!(text.ends_with(&fixture.file_ends_with), "{}", fixture.name);
            let ParsedMarkdown::Managed(parsed) = parse_markdown(&object.relative_path, &bytes)
            else {
                panic!("{}: managed object expected", fixture.name)
            };
            assert_eq!(parsed.body, fixture.expected_body, "{}", fixture.name);
        }
    }

    #[test]
    fn manifest_parser_sorts_and_deduplicates_plugins() {
        let manifest = parse_workspace_manifest(
            b"id: workspace_01j00000000000000000000000\nformat_version: 1\ncreated: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\nenabled_plugins: [tasks, notes, tasks]\nignore: []\n",
        )
        .unwrap();
        assert_eq!(manifest.enabled_plugins, ["notes", "tasks"]);
    }

    #[test]
    fn a_manifest_with_a_name_key_opens_and_drops_it_when_written() {
        let manifest = parse_workspace_manifest(
            b"id: workspace_01j00000000000000000000000\nformat_version: 1\nname: Example\ncreated: 2026-08-27T12:00:00Z\nupdated: 2026-08-27T12:00:00Z\nenabled_plugins: []\nignore: []\n",
        )
        .unwrap();
        let written = serialize_workspace_manifest(&manifest).unwrap();
        assert!(!written.contains("name"), "{written}");
        assert_eq!(
            parse_workspace_manifest(written.as_bytes()).unwrap(),
            manifest
        );
    }

    /// The shared fixture's object paths: an instruction file or anything in
    /// a `.agents` folder is reserved.
    #[test]
    fn instruction_paths_match_the_fixture() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../docs/workspace-format/fixtures/agent-files-v1.json"
        ))
        .unwrap();
        for case in fixture["object_paths"].as_array().unwrap() {
            let path = case["path"].as_str().unwrap();
            let reserved = case["reserved"].as_bool().unwrap();
            assert_eq!(
                validate_managed_object_path(path) == Err(ManagedObjectPathError::Reserved),
                reserved,
                "{path}"
            );
            assert_eq!(is_instruction_path(path), reserved, "{path}");
        }
    }

    #[test]
    fn managed_object_paths_reject_internal_and_non_markdown_destinations() {
        assert_eq!(
            validate_managed_object_path(".noura/note.md"),
            Err(ManagedObjectPathError::Reserved)
        );
        for skill in [
            ".agents/skills/pdf-forms/SKILL.md",
            ".Agents/Skills/notes.md",
        ] {
            assert_eq!(
                validate_managed_object_path(skill),
                Err(ManagedObjectPathError::Reserved),
                "{skill}"
            );
        }
        for instructions in [
            ".agents/notes.md",
            "AGENTS.md",
            "Tasks/AGENTS.md",
            "Projects/AGENTS/AGENTS.md",
            "Notes/agents.MD",
            "Clients/AGENTS.override.md",
            "Notes/.Agents/x.md",
        ] {
            assert_eq!(
                validate_managed_object_path(instructions),
                Err(ManagedObjectPathError::Reserved),
                "{instructions}"
            );
        }
        assert_eq!(validate_managed_object_path("Tasks/AGENTS 1.md"), Ok(()));
        assert_eq!(
            validate_managed_object_path("Notes/Agents notes.md"),
            Ok(())
        );
        assert_eq!(
            validate_managed_object_path("notes/note.txt"),
            Err(ManagedObjectPathError::UnsupportedExtension)
        );
        assert_eq!(
            validate_managed_object_path("notes/../note.md"),
            Err(ManagedObjectPathError::Unsafe)
        );
        assert!(validate_managed_object_path("notes/note.md").is_ok());
    }

    proptest::proptest! {
        /// libyaml double-quotes any string that holds U+0085, so its output
        /// for such strings shows the escapes `double_quoted` has to match.
        #[test]
        fn double_quoted_strings_match_libyaml(
            before in proptest::collection::vec(proptest::char::any(), 0..16),
            after in proptest::collection::vec(proptest::char::any(), 0..16),
        ) {
            let text = format!(
                "{}\u{85}{}",
                String::from_iter(before),
                String::from_iter(after)
            );
            let libyaml = serde_yaml_ng::to_string(&text).unwrap();
            proptest::prop_assert_eq!(libyaml, format!("{}\n", double_quoted(&text)));
        }
    }

    #[test]
    fn double_quoted_strings_read_back_unchanged() {
        let text = "\0\u{7}\u{8}\t\n\u{b}\u{c}\r\u{1b}\"\\\u{7f}\u{85}\u{9f}\u{a0}\u{2028}\u{2029}\u{feff}\u{fffe}\u{e000}\u{1f600}'#: -";
        let quoted = double_quoted(text);
        assert_eq!(serde_yaml_ng::from_str::<String>(&quoted).unwrap(), text);
    }

    /// Text heavy on the line breaks libyaml writes raw or escapes.
    fn line_break_text() -> impl proptest::strategy::Strategy<Value = String> {
        use proptest::strategy::Strategy as _;
        proptest::collection::vec(
            proptest::sample::select(
                &[
                    "\u{2028}", "\u{2029}", "\n", "\r", "\u{85}", " ", "a", "'", "- ", "---",
                ][..],
            ),
            0..8,
        )
        .prop_map(|pieces| pieces.concat())
    }

    fn line_break_value() -> impl proptest::strategy::Strategy<Value = serde_json::Value> {
        use proptest::strategy::Strategy as _;
        let leaf = proptest::prop_oneof![
            1 => proptest::strategy::Just(serde_json::Value::Null),
            4 => line_break_text().prop_map(serde_json::Value::String),
        ];
        leaf.prop_recursive(3, 12, 3, |inner| {
            proptest::prop_oneof![
                proptest::collection::vec(inner.clone(), 0..3).prop_map(serde_json::Value::Array),
                proptest::collection::btree_map(line_break_text(), inner, 0..3)
                    .prop_map(|map| serde_json::Value::Object(map.into_iter().collect())),
            ]
        })
    }

    proptest::proptest! {
        /// The frontmatter is libyaml's output unless that output lacks a
        /// final line feed. Then it still reads back as the same mapping.
        #[test]
        fn frontmatter_keeps_libyaml_bytes_unless_they_lack_a_final_line_feed(
            entries in proptest::collection::vec((line_break_text(), line_break_value()), 0..4),
        ) {
            let entries = entries
                .iter()
                .map(|(key, value)| (key.as_str(), value.clone()))
                .collect::<Vec<_>>();
            let mut mapping = serde_yaml_ng::Mapping::new();
            for (key, value) in &entries {
                mapping.insert(
                    serde_yaml_ng::Value::String((*key).to_owned()),
                    serde_yaml_ng::to_value(value).unwrap(),
                );
            }
            let libyaml = serde_yaml_ng::to_string(&mapping).unwrap();
            let written = frontmatter_yaml(&entries).unwrap();
            if libyaml.ends_with('\n') {
                proptest::prop_assert_eq!(written, libyaml);
            } else {
                proptest::prop_assert!(written.ends_with("\"\n"), "{:?}", written);
                let read: serde_yaml_ng::Mapping = serde_yaml_ng::from_str(&written).unwrap();
                proptest::prop_assert_eq!(read, mapping);
            }
        }
    }

    #[test]
    fn only_a_last_literal_block_ending_in_a_line_separator_is_double_quoted() {
        let mut object = WorkspaceObject {
            id: "note_01j00000000000000000000000".into(),
            object_type: "note".into(),
            title: "example".into(),
            body: String::new(),
            relative_path: "notes/example.md".into(),
            revision: String::new(),
            created: None,
            updated: Some("\na\u{2028}".into()),
            properties: BTreeMap::from([
                ("a".into(), serde_json::json!("Boil.\nServe.\u{2028}")),
                (
                    "b".into(),
                    serde_json::json!(["x\u{2029}", {"k": "y\n\u{2029}"}]),
                ),
            ]),
        };
        let bytes = String::from_utf8(serialize_object(&object).unwrap()).unwrap();
        // libyaml's own forms, with raw separators, except for the last value.
        assert_eq!(
            bytes,
            "---\nid: note_01j00000000000000000000000\ntype: note\na: |\n  Boil.\n  Serve.\u{2028}b:\n- 'x\u{2029}  '\n- k: |+\n    y\n\u{2029}updated: \"\\na\\L\"\n---\n"
        );
        let ParsedMarkdown::Managed(parsed) = parse_markdown("notes/example.md", bytes.as_bytes())
        else {
            panic!("the canonical bytes must stay managed");
        };
        object.revision = parsed.revision.clone();
        assert_eq!(parsed, object);
    }
}
