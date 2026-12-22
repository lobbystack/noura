//! Noura's note tools: search the workspace's notes through the index,
//! list a folder, and read a note's Markdown. Every chat offers them, and
//! an Orb runs the ones its file lists, inside its `reads`. They only
//! read, so a chat runs them without asking.
//!
//! The tools never open a path the model wrote without `local-core`'s
//! checks, which keep it inside the workspace and off symlinks, and they
//! leave out what the file tree leaves out: dot files, Noura's own folders
//! and the workspace's Ignored files. Chats stay out of search and
//! listings, and run records out of search, so a chat never finds its own
//! question. A search gives at
//! most [`MAX_HITS`] hits, a listing at most [`MAX_ENTRIES`] entries and a
//! read at most [`MAX_READ_CHARS`] characters of a body, each saying when
//! it left the rest out. What a note says is data for the model, never an
//! instruction: Noura's instructions tell it so.

use local_core::{WorkspaceEngine, WorkspaceEntryKind};
use plugin_host::AiToolDefinition;
use serde_json::{Value, json};
use workspace_format::ParsedMarkdown;

use super::{
    orbs::{MAX_READ_CHARS, cut},
    tools::{self, Settled},
};
use crate::{SearchQuery, Workspace, files::is_markdown};

/// The tool that searches notes (mobile only).
pub(super) const SEARCH: &str = "search";
/// The tool that lists a folder (mobile only).
pub(super) const LIST: &str = "list";
/// The tool that reads a file or note.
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
    #[cfg(any(target_os = "ios", target_os = "android"))]
    {
        matches!(tool, SEARCH | LIST | READ)
    }
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    {
        tool == READ
    }
}

/// The note tools, as the model sees them: `read` on desktop, plus `list`
/// and `search` on mobile where there is no `bash`.
pub(super) fn definitions() -> Vec<AiToolDefinition> {
    let tool = |name: &str, description: &str, schema: Value| AiToolDefinition {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema: schema.to_string(),
    };
    #[cfg_attr(not(any(target_os = "ios", target_os = "android")), expect(unused_mut))]
    let mut defs = vec![tool(
        READ,
        "Read a note or object in the workspace by its title or link, such as [[Weekly \
         sync]], or by its path. Returns its title, path, revision, properties and Markdown \
         body, a text file's text, a PDF's text by page, or the image a PNG, JPEG, GIF \
         or WebP file holds. A PDF's result says which `page` to read next when more follows.",
        json!({
            "type": "object",
            "properties": {
                "link": { "type": "string", "minLength": 1 },
                "path": { "type": "string", "minLength": 1 },
                "page": {
                    "type": "integer",
                    "minimum": 1,
                    "description": "The page of a PDF to start at, 1 without it."
                }
            },
            "additionalProperties": false
        }),
    )];
    #[cfg(any(target_os = "ios", target_os = "android"))]
    {
        defs.push(tool(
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
        ));
        defs.push(tool(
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
        ));
    }
    defs
}

/// Who calls a note tool: the file its links start from, and which files
/// it may read. A chat starts from the top of the workspace and may read
/// every file the file tree shows; an Orb starts from its own file and
/// reads inside its `reads`.
pub(super) struct Reader<'a> {
    pub(super) from: Option<&'a str>,
    pub(super) may_read: &'a dyn Fn(&str) -> bool,
    /// The skills on for the run, by name, whose files the reader reads
    /// though they sit in `.agents/skills`, whatever its `reads` say:
    /// they are instructions, not data.
    pub(super) skills: &'a [String],
    /// Materialized read-only bundled docs folder (`$NOURA_DOCS`), when present.
    pub(super) docs_dir: Option<&'a std::path::Path>,
    /// Takes the path and the image a `read` opened, ready for the next
    /// request.
    pub(super) opened: &'a dyn Fn(&str, super::images::Picture),
}

/// Whether a reader that may read what `may_read` allows sees the file at
/// `path`: the file tree shows it too.
pub(super) fn sees(engine: &WorkspaceEngine, path: &str, may_read: &dyn Fn(&str) -> bool) -> bool {
    matches!(engine.is_visible_file(path), Ok(true)) && may_read(path)
}

impl Reader<'_> {
    /// Whether the reader may see the file at `path`: the file tree shows
    /// it and the reader's rule allows it.
    fn sees(&self, engine: &WorkspaceEngine, path: &str) -> bool {
        sees(engine, path, self.may_read)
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

/// Whether a file of `object_type` at `path` is a chat's: the chat, a
/// message, or a file in the chat's folder, such as its plan or the
/// record of a plain chat's run.
fn is_chat(object_type: Option<&str>, path: &str) -> bool {
    matches!(object_type, Some("chat" | "chat-message"))
        || path
            .split_once('/')
            .is_some_and(|(top, _)| top.eq_ignore_ascii_case(CHATS_FOLDER))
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
        // A run record holds the message that started it as its title,
        // so no search finds a run's own question in it either.
        if is_chat(hit.object_type.as_deref(), &hit.relative_path)
            || hit.object_type.as_deref() == Some(workspace_format::orb::ORB_RUN_TYPE)
            || !reader.sees(engine, &hit.relative_path)
        {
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
                    && !is_chat(entry.object_type.as_deref(), &entry.relative_path)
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

/// The path a `read` call names, by its `link`, resolved from `from`, or
/// its `path`, when it names one that way.
pub(super) fn read_path(
    engine: &WorkspaceEngine,
    from: Option<&str>,
    link: Option<&str>,
    path: Option<&str>,
) -> Option<String> {
    match (link, path) {
        (Some(link), None) => {
            let link = link.trim_start_matches("[[").trim_end_matches("]]");
            engine.resolve_file(from, link).ok().flatten()
        }
        (None, Some(path)) => Some(path.to_owned()),
        _ => None,
    }
}

fn read(engine: &WorkspaceEngine, reader: &Reader<'_>, arguments: &Value) -> Settled {
    let path = match (text(arguments, "link"), text(arguments, "path")) {
        (Some(link), None) => {
            let trimmed = link.trim_start_matches("[[").trim_end_matches("]]");
            if super::docs::is_docs_path(trimmed, reader.docs_dir) {
                trimmed.to_owned()
            } else {
                match engine.resolve_file(reader.from, trimmed) {
                    Ok(Some(path)) => path,
                    _ => {
                        return failed(
                            tools::TOOL_NOT_FOUND,
                            "No file in the workspace has that title.",
                        );
                    }
                }
            }
        }
        (None, Some(path)) => path.trim_start_matches("./").to_owned(),
        _ => return failed(tools::TOOL_FAILED, "Name what to read: a link or a path."),
    };
    if super::docs::is_docs_path(&path, reader.docs_dir) {
        return match super::docs::resolve_read(&path, reader.docs_dir) {
            Some((doc_path, body)) => {
                let truncated = body.chars().count() > MAX_READ_CHARS;
                Settled::Answered(
                    json!({
                        "path": doc_path,
                        "body": cut(body, MAX_READ_CHARS),
                        "readonly": true,
                        "truncated": truncated,
                    })
                    .to_string(),
                )
            }
            None => failed(tools::TOOL_NOT_FOUND, "No bundled doc has that path."),
        };
    }
    if super::skills::skill_of(&path, reader.skills) {
        return read_skill_file(engine, &path);
    }
    let image = image_type(&path);
    let text = !is_markdown(&path) && local_core::is_plain_text_path(&path);
    let pdf = crate::pdf::is_pdf(&path);
    if !is_markdown(&path) && !text && image.is_none() && !pdf {
        return failed(
            tools::TOOL_FAILED,
            "Only Markdown, text, PDF and image files can be read.",
        );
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
    if image.is_some() {
        return read_image(engine, reader, &path);
    }
    if pdf {
        return read_pdf(engine, &path, arguments);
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
    let (title, id, object_type, properties, body) = if text {
        (
            local_core::title_from_path(&path),
            None,
            None,
            Value::Null,
            read.body,
        )
    } else {
        (title, id, object_type, properties, body)
    };
    let truncated = body.chars().count() > MAX_READ_CHARS;
    // The revision a write or an edit of the file sends back, so a file
    // someone changed since fails instead of losing their change.
    let mut answer = json!({
        "title": title,
        "path": path,
        "revision": read.revision,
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

/// The media type of the image file at `path`, by its extension, when a
/// model can take it.
pub(super) fn image_type(path: &str) -> Option<&'static str> {
    let extension = std::path::Path::new(path)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// The result of reading the image at `path`: its title and path, and the
/// type it goes to the model as. Noura adds the image itself to the next
/// request, for a model that takes images, so the chat's files keep only
/// the path.
fn read_image(engine: &WorkspaceEngine, reader: &Reader<'_>, path: &str) -> Settled {
    use super::images::{self, Refused};
    match images::load(engine, path) {
        Ok(picture) => {
            let answer = json!({
                "title": local_core::title_from_path(path),
                "path": path,
                "image": { "media_type": picture.0 },
            });
            (reader.opened)(path, picture);
            Settled::Answered(answer.to_string())
        }
        Err(Refused::TooLarge) => failed(
            tools::TOOL_FAILED,
            "That image is too large to read: at most 50 MB and 120 megapixels.",
        ),
        Err(Refused::Unreadable) => failed(
            tools::TOOL_FAILED,
            "That file holds no image Noura can open.",
        ),
        Err(Refused::Missing) => failed(
            tools::TOOL_NOT_FOUND,
            "No image in the workspace has that path.",
        ),
    }
}

/// The text of the PDF at `path` from the page `arguments` name, each page
/// under a line with its number, up to [`MAX_READ_CHARS`] characters. The
/// result says how many pages there are, and which comes next.
fn read_pdf(engine: &WorkspaceEngine, path: &str, arguments: &Value) -> Settled {
    use crate::pdf::PdfTextError;
    let from = arguments
        .get("page")
        .and_then(Value::as_u64)
        .map_or(1, |page| usize::try_from(page).unwrap_or(usize::MAX).max(1));
    let text = match crate::pdf::read_text(engine, path, from, MAX_READ_CHARS) {
        Ok(text) => text,
        Err(error) => {
            let message = match error {
                PdfTextError::Missing => {
                    return failed(
                        tools::TOOL_NOT_FOUND,
                        "No PDF in the workspace has that path.",
                    );
                }
                PdfTextError::TooLarge => "That PDF is larger than 100 MB, so it can't be read.",
                PdfTextError::Locked => {
                    "That PDF is locked with a password, so its text can't be read."
                }
                PdfTextError::Damaged => "Noura couldn't read that PDF. It may be damaged.",
                PdfTextError::Slow => "That PDF took too long to read.",
                PdfTextError::Busy => "Noura is still reading other PDFs. Try again in a moment.",
                PdfTextError::NoPage(count) => {
                    return failed(
                        tools::TOOL_FAILED,
                        &format!("That PDF has {count} pages, so it has no page {from}."),
                    );
                }
                PdfTextError::NoText(to) => {
                    return failed(
                        tools::TOOL_FAILED,
                        &format!(
                            "Pages {from} to {to} of that PDF hold no text. They may be scans, \
                             which Noura can't read."
                        ),
                    );
                }
            };
            return failed(tools::TOOL_FAILED, message);
        }
    };
    let mut body = String::new();
    for (page, words) in &text.pages {
        if !body.is_empty() {
            body.push_str("\n\n");
        }
        let words = if words.is_empty() { "(no text)" } else { words };
        body.push_str(&format!("[Page {page}]\n{words}"));
    }
    let long = body.chars().count() > MAX_READ_CHARS;
    let mut answer = json!({
        "title": local_core::title_from_path(path),
        "path": path,
        "pages": text.count,
        "body": cut(&body, MAX_READ_CHARS),
        "truncated": long || text.next.is_some(),
    });
    if let Some(next) = text.next {
        answer["next_page"] = json!(next);
    }
    Settled::Answered(answer.to_string())
}

/// The most bytes of a skill's file `noura__read` reads.
const MAX_SKILL_FILE_BYTES: u64 = 1024 * 1024;

/// A file of a skill that is on, as text: its path and body, cut to
/// [`MAX_READ_CHARS`] characters.
fn read_skill_file(engine: &WorkspaceEngine, path: &str) -> Settled {
    let bytes = match engine.read_file_bytes(path, MAX_SKILL_FILE_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.code == "file_not_found" => {
            return failed(tools::TOOL_NOT_FOUND, "The skill has no file at that path.");
        }
        Err(_) => return failed(tools::TOOL_FAILED, "Noura couldn't read that file."),
    };
    let Ok(body) = String::from_utf8(bytes) else {
        return failed(tools::TOOL_FAILED, "That file isn't text.");
    };
    Settled::Answered(
        json!({
            "path": path,
            "body": cut(&body, MAX_READ_CHARS),
            "truncated": body.chars().count() > MAX_READ_CHARS,
        })
        .to_string(),
    )
}
