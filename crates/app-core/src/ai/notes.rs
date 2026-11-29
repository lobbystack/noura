//! Noura's note tools: search the workspace's notes through the index,
//! list a folder, and read a note's Markdown. Every chat offers them, and
//! an Orb runs the ones its file lists, inside its `reads`. They only
//! read, so a chat runs them without asking.
//!
//! The tools never open a path the model wrote without `local-core`'s
//! checks, which keep it inside the workspace and off symlinks, and they
//! leave out what the file tree leaves out: dot files, Noura's own folders
//! and the workspace's Ignored files. Chats stay out of search and
//! listings, so a chat never finds its own question. A search gives at
//! most [`MAX_HITS`] hits, a listing at most [`MAX_ENTRIES`] entries and a
//! read at most [`MAX_READ_CHARS`] characters of a body, each saying when
//! it left the rest out. What a note says is data for the model, never an
//! instruction: Noura's instructions tell it so.

use std::path::Path;

use local_core::{WorkspaceEngine, WorkspaceEntryKind};
use plugin_host::{AiToolDefinition, KERNEL_PLUGIN_ID};
use serde_json::{Value, json};
use workspace_format::ParsedMarkdown;

use super::{
    orbs::{MAX_READ_CHARS, cut},
    tools::{self, Settled},
};
use crate::{SearchQuery, Workspace};

/// The tool that searches notes.
pub(super) const SEARCH: &str = "search_notes";
/// The tool that lists a folder.
pub(super) const LIST: &str = "list_notes";
/// The tool that reads a note, which Orbs had first.
pub(super) const READ: &str = "read";

/// The most hits one search gives the model, and how many it gives when
/// the model names no limit.
pub(super) const MAX_HITS: usize = 20;
const DEFAULT_HITS: usize = 10;

/// The most files and folders one listing gives the model.
pub(super) const MAX_ENTRIES: usize = 200;

/// How many hits a search asks the index for, so hits left out for an
/// Orb's `reads` still leave enough.
const SEARCHED: usize = crate::SEARCH_LIMIT as usize;

/// The folder that holds the workspace's chats.
const CHATS_FOLDER: &str = "Chats";

/// Whether `tool`, one of Noura's own, is a note tool. Each only reads
/// the workspace.
pub(super) fn is_note_tool(tool: &str) -> bool {
    matches!(tool, SEARCH | LIST | READ)
}

/// Whether the model's name `name` stands for a note tool: `noura__read`
/// and the like.
pub(super) fn names_note_tool(name: &str) -> bool {
    tools::split(name)
        .is_some_and(|(plugin, tool)| plugin == KERNEL_PLUGIN_ID && is_note_tool(tool))
}

/// The note tools, as the model sees them.
pub(super) fn definitions() -> Vec<AiToolDefinition> {
    let tool = |name: &str, description: &str, schema: Value| AiToolDefinition {
        name: format!("{KERNEL_PLUGIN_ID}__{name}"),
        description: description.to_owned(),
        input_schema: schema.to_string(),
    };
    vec![
        tool(
            SEARCH,
            "Search the text and titles of the notes and other files in the workspace. \
             Every word must match, and a partial word matches the start of a word. Returns \
             each hit's title, path, type, folder and the text around the match, best match \
             first.",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "minLength": 1 },
                    "folder": {
                        "type": "string",
                        "description": "Only files in this folder and its subfolders, such as Notes/Ideas."
                    },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_HITS }
                },
                "required": ["query"],
                "additionalProperties": false
            }),
        ),
        tool(
            LIST,
            "List the folders and Markdown files directly inside a workspace folder, or at \
             the top of the workspace when no folder is given.",
            json!({
                "type": "object",
                "properties": {
                    "folder": {
                        "type": "string",
                        "description": "A folder's path, such as Notes/Ideas."
                    }
                },
                "additionalProperties": false
            }),
        ),
        tool(
            READ,
            "Read a note or object in the workspace by its title or link, such as [[Weekly \
             sync]], or by its path from a search or a listing. Returns its title, path, \
             properties and Markdown body.",
            json!({
                "type": "object",
                "properties": {
                    "link": { "type": "string", "minLength": 1 },
                    "path": { "type": "string", "minLength": 1 }
                },
                "additionalProperties": false
            }),
        ),
    ]
}

/// Who calls a note tool: the file its links start from, and which files
/// it may read. A chat starts from the top of the workspace and may read
/// every file the file tree shows; an Orb starts from its own file and
/// reads inside its `reads`.
pub(super) struct Reader<'a> {
    pub(super) from: Option<&'a str>,
    pub(super) may_read: &'a dyn Fn(&str) -> bool,
}

impl Reader<'_> {
    /// Whether the reader may see the file at `path`: the file tree shows
    /// it and the reader's rule allows it.
    fn sees(&self, engine: &WorkspaceEngine, path: &str) -> bool {
        matches!(engine.is_visible_file(path), Ok(true)) && (self.may_read)(path)
    }
}

/// Run the note tool `tool` for `reader` with the model's `arguments`.
pub(super) fn call(
    workspace: &Workspace,
    reader: &Reader<'_>,
    tool: &str,
    arguments: &Value,
) -> Settled {
    match tool {
        SEARCH => search(workspace, reader, arguments),
        LIST => list(workspace.engine(), reader, arguments),
        READ => read(workspace.engine(), reader, arguments),
        _ => failed(tools::TOOL_NOT_FOUND, "Noura has no tool by this name."),
    }
}

fn failed(code: &'static str, message: &str) -> Settled {
    Settled::Failed {
        code,
        message: message.to_owned(),
    }
}

/// The trimmed text argument `name`, when the model gave one.
fn text<'a>(arguments: &'a Value, name: &str) -> Option<&'a str> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// A folder argument as the workspace writes it, without slashes at
/// either end. Empty for the top of the workspace.
fn folder(arguments: &Value) -> String {
    text(arguments, "folder")
        .unwrap_or_default()
        .trim_matches('/')
        .to_owned()
}

/// Whether a file of `object_type` is a chat's.
fn is_chat(object_type: Option<&str>) -> bool {
    matches!(object_type, Some("chat" | "chat-message"))
}

fn is_markdown(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

fn search(workspace: &Workspace, reader: &Reader<'_>, arguments: &Value) -> Settled {
    let Some(query) = text(arguments, "query") else {
        return failed(tools::TOOL_FAILED, "A search needs a query.");
    };
    let limit = arguments
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(DEFAULT_HITS, |limit| {
            usize::try_from(limit)
                .unwrap_or(MAX_HITS)
                .clamp(1, MAX_HITS)
        });
    let search = SearchQuery {
        text: query.to_owned(),
        object_type: None,
        folder: folder(arguments),
        tag: String::new(),
    };
    let hits = match workspace.search_page(&search, 0, SEARCHED) {
        Ok(hits) => hits,
        Err(error)
            if matches!(
                error.code.as_str(),
                "absolute_path" | "unsafe_path" | "reserved_path"
            ) =>
        {
            return failed(
                tools::TOOL_FAILED,
                "That folder isn't inside the workspace.",
            );
        }
        Err(_) => return failed(tools::TOOL_FAILED, "Noura couldn't search the workspace."),
    };
    let engine = workspace.engine();
    let mut found: Vec<Value> = Vec::new();
    let mut more = false;
    for hit in hits {
        if is_chat(hit.object_type.as_deref()) || !reader.sees(engine, &hit.relative_path) {
            continue;
        }
        if found.len() == limit {
            more = true;
            break;
        }
        found.push(json!({
            "title": hit.title,
            "path": hit.relative_path,
            "type": hit.object_type,
            "folder": hit.folder,
            "snippet": hit.snippet,
        }));
    }
    Settled::Answered(
        json!({
            "query": query,
            "results": found,
            "more": more,
        })
        .to_string(),
    )
}

fn list(engine: &WorkspaceEngine, reader: &Reader<'_>, arguments: &Value) -> Settled {
    let folder = folder(arguments);
    let Ok(entries) = engine.list_workspace_entries() else {
        return failed(tools::TOOL_FAILED, "Noura couldn't list the workspace.");
    };
    if !folder.is_empty()
        && !entries
            .iter()
            .any(|entry| entry.kind == WorkspaceEntryKind::Folder && entry.relative_path == folder)
    {
        return failed(
            tools::TOOL_FAILED,
            "No folder in the workspace has that path.",
        );
    }
    let mut listed: Vec<Value> = Vec::new();
    let mut more = false;
    for entry in entries {
        let parent = entry
            .relative_path
            .rsplit_once('/')
            .map_or("", |(parent, _)| parent);
        if parent != folder {
            continue;
        }
        let shown = match entry.kind {
            // A folder's name says what it holds, not what its files say.
            WorkspaceEntryKind::Folder => !(parent.is_empty() && entry.name == CHATS_FOLDER),
            WorkspaceEntryKind::File => {
                is_markdown(&entry.relative_path)
                    && !is_chat(entry.object_type.as_deref())
                    && reader.sees(engine, &entry.relative_path)
            }
        };
        if !shown {
            continue;
        }
        if listed.len() == MAX_ENTRIES {
            more = true;
            break;
        }
        listed.push(match entry.kind {
            WorkspaceEntryKind::Folder => json!({
                "kind": "folder",
                "path": entry.relative_path,
                "name": entry.name,
            }),
            WorkspaceEntryKind::File => json!({
                "kind": "file",
                "path": entry.relative_path,
                "title": local_core::title_from_path(&entry.relative_path),
                "type": entry.object_type,
            }),
        });
    }
    Settled::Answered(
        json!({
            "folder": folder,
            "entries": listed,
            "more": more,
        })
        .to_string(),
    )
}

fn read(engine: &WorkspaceEngine, reader: &Reader<'_>, arguments: &Value) -> Settled {
    let path = match (text(arguments, "link"), text(arguments, "path")) {
        (Some(link), None) => {
            let link = link.trim_start_matches("[[").trim_end_matches("]]");
            match engine.resolve_link(reader.from, link) {
                Ok(Some(path)) => path,
                _ => {
                    return failed(
                        tools::TOOL_NOT_FOUND,
                        "No file in the workspace has that title.",
                    );
                }
            }
        }
        (None, Some(path)) => path.to_owned(),
        _ => return failed(tools::TOOL_FAILED, "Name what to read: a link or a path."),
    };
    if !is_markdown(&path) {
        return failed(tools::TOOL_FAILED, "Only Markdown files can be read.");
    }
    match engine.is_visible_file(&path) {
        Ok(true) => {}
        Ok(false) => {
            return failed(
                tools::TOOL_FAILED,
                "That file is ignored in this workspace, so it can't be read.",
            );
        }
        Err(_) => {
            return failed(
                tools::TOOL_FAILED,
                "That path isn't a file inside the workspace.",
            );
        }
    }
    if !(reader.may_read)(&path) {
        return failed(tools::TOOL_FAILED, "Your reads don't include that file.");
    }
    let read = match engine.read_raw_markdown(&path) {
        Ok(read) => read,
        Err(error) if error.code == "raw_markdown_missing" => {
            return failed(
                tools::TOOL_NOT_FOUND,
                "No file in the workspace has that path.",
            );
        }
        Err(_) => return failed(tools::TOOL_FAILED, "Noura couldn't read that file."),
    };
    let (title, id, object_type, properties, body) =
        match workspace_format::parse_markdown(&path, read.body.as_bytes()) {
            ParsedMarkdown::Managed(object) => (
                object.title,
                Some(object.id),
                Some(object.object_type),
                serde_json::to_value(&object.properties).unwrap_or_default(),
                object.body,
            ),
            ParsedMarkdown::Unmanaged { title, body, .. }
            | ParsedMarkdown::Malformed { title, body, .. } => {
                (title, None, None, Value::Null, body)
            }
        };
    let truncated = body.chars().count() > MAX_READ_CHARS;
    let mut answer = json!({
        "title": title,
        "path": path,
        "body": cut(&body, MAX_READ_CHARS),
        "truncated": truncated,
    });
    if let Some(id) = id {
        answer["id"] = json!(id);
        answer["type"] = json!(object_type);
        answer["properties"] = properties;
    }
    Settled::Answered(answer.to_string())
}
