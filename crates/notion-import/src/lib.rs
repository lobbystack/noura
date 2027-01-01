use std::collections::{HashMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use pulldown_cmark::{Event, Options, Parser, Tag};
use workspace_format::links::LinkTargets;

/// A file prepared for import into a Noura workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedFile {
    /// The cleaned workspace-relative path.
    pub path: String,

    /// The file's contents, stored as bytes.
    pub content: Vec<u8>,
}

/// Errors that can occur while importing a Notion export.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The export directory couldn't be read.
    #[error("couldn't read the export directory {path:?}")]
    ReadDirectory {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// A file couldn't be read.
    #[error("couldn't read file {path:?}")]
    ReadFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// A file has an unsafe or invalid relative path.
    #[error("invalid relative path: {0:?}")]
    InvalidPath(PathBuf),

    /// Multiple files would have the same cleaned output path.
    #[error("multiple files produce the same output path: {0}")]
    OutputPathCollision(String),

    /// A Markdown file doesn't contain valid UTF-8 text.
    #[error("Markdown file isn't valid UTF-8: {path:?}")]
    InvalidMarkdown {
        path: PathBuf,
        #[source]
        source: std::str::Utf8Error,
    },

    /// A symbolic link was found in the export.
    #[error("symbolic links are not supported: {0:?}")]
    SymlinkNotAllowed(PathBuf),

    /// An unsupported filesystem entry was found in the export.
    #[error("unsupported filesystem entry: {0:?}")]
    UnsupportedEntry(PathBuf),
}

/// A file discovered in the original Notion export.
struct SourceFile {
    path: PathBuf,
    content: Vec<u8>,
}
/// A source file together with its cleaned destination path.
struct FileMapping {
    source: SourceFile,
    output_path: String,
}

/// Recursively collects regular files from an extracted Notion export.
fn collect_files(
    root: &Path,
    directory: &Path,
    files: &mut Vec<SourceFile>,
) -> Result<(), ImportError> {
    let entries = fs::read_dir(directory).map_err(|source| ImportError::ReadDirectory {
        path: directory.to_path_buf(),
        source,
    })?;

    for entry in entries {
        let entry = entry.map_err(|source| ImportError::ReadDirectory {
            path: directory.to_path_buf(),
            source,
        })?;

        let file_type = entry
            .file_type()
            .map_err(|source| ImportError::ReadDirectory {
                path: entry.path(),
                source,
            })?;

        let path = entry.path();

        if file_type.is_symlink() {
            return Err(ImportError::SymlinkNotAllowed(path));
        }

        if file_type.is_dir() {
            collect_files(root, &path, files)?;
        } else if file_type.is_file() {
            let relative_path = path
                .strip_prefix(root)
                .map_err(|_| ImportError::InvalidPath(path.clone()))?;

            let content = fs::read(&path).map_err(|source| ImportError::ReadFile {
                path: path.clone(),
                source,
            })?;

            files.push(SourceFile {
                path: relative_path.to_path_buf(),
                content,
            });
        } else {
            return Err(ImportError::UnsupportedEntry(path));
        }
    }

    Ok(())
}

/// Imports an already-extracted Notion export folder.
pub fn import_notion_export(folder: &Path) -> Result<Vec<ImportedFile>, ImportError> {
    let root = fs::canonicalize(folder).map_err(|source| ImportError::ReadDirectory {
        path: folder.to_path_buf(),
        source,
    })?;

    let mut files = Vec::new();

    collect_files(&root, &root, &mut files)?;

    files.sort_by(|a, b| a.path.cmp(&b.path));

    let mut mappings = Vec::new();
    let mut output_paths = HashSet::new();

    for file in files {
        let output_path = clean_relative_path(&file.path)?;

        if !output_paths.insert(output_path.clone()) {
            return Err(ImportError::OutputPathCollision(output_path));
        }

        mappings.push(FileMapping {
            source: file,
            output_path,
        });
    }

    // Match original Notion paths to their cleaned Noura paths.
    let original_to_output: HashMap<PathBuf, String> = mappings
        .iter()
        .map(|mapping| (mapping.source.path.clone(), mapping.output_path.clone()))
        .collect();

    // Build Noura's link index from the Markdown files.
    let link_targets = LinkTargets::new(
        mappings
            .iter()
            .filter(|mapping| {
                Path::new(&mapping.output_path).extension() == Some(std::ffi::OsStr::new("md"))
            })
            .map(|mapping| mapping.output_path.as_str()),
    );

    // Rewrite links before returning the imported files.
    let mut imported = Vec::new();

    for mut mapping in mappings {
        if Path::new(&mapping.output_path).extension() == Some(std::ffi::OsStr::new("md")) {
            let markdown = std::str::from_utf8(&mapping.source.content).map_err(|source| {
                ImportError::InvalidMarkdown {
                    path: mapping.source.path.clone(),
                    source,
                }
            })?;

            let rewritten = rewrite_markdown_links(
                markdown,
                &mapping.source.path,
                &mapping.output_path,
                &original_to_output,
                &link_targets,
            )?;

            mapping.source.content = rewritten.into_bytes();
        }

        imported.push(ImportedFile {
            path: mapping.output_path,
            content: mapping.source.content,
        });
    }

    Ok(imported)
}

/// Cleans every component of a relative export path.
fn clean_relative_path(path: &Path) -> Result<String, ImportError> {
    let mut parts = Vec::new();

    for component in path.components() {
        match component {
            Component::Normal(part) => {
                let name = part
                    .to_str()
                    .ok_or_else(|| ImportError::InvalidPath(path.to_path_buf()))?;

                let name = strip_notion_id(name);
                let name = workspace_format::normalize_file_name(&name);

                if name.is_empty() {
                    return Err(ImportError::InvalidPath(path.to_path_buf()));
                }

                parts.push(name);
            }
            _ => return Err(ImportError::InvalidPath(path.to_path_buf())),
        }
    }

    Ok(parts.join("/"))
}

/// Builds a Markdown link path from one cleaned file path to another.
fn relative_output_path(source: &str, target: &str) -> String {
    let source_parent = Path::new(source).parent().unwrap_or(Path::new(""));

    let source_components: Vec<_> = source_parent.components().collect();
    let target_components: Vec<_> = Path::new(target).components().collect();

    let common = source_components
        .iter()
        .zip(&target_components)
        .take_while(|(left, right)| left == right)
        .count();

    let mut parts = vec!["..".to_string(); source_components.len() - common];

    parts.extend(
        target_components[common..]
            .iter()
            .map(|component| component.as_os_str().to_string_lossy().into_owned()),
    );

    parts.join("/")
}

/// Encodes a relative file path for use as a Markdown URL.
fn encode_output_path(path: &str) -> String {
    const PATH_SEGMENT: &AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'"')
        .add(b'#')
        .add(b'%')
        .add(b'<')
        .add(b'>')
        .add(b'?')
        .add(b'[')
        .add(b']')
        .add(b'\\')
        .add(b'^')
        .add(b'`')
        .add(b'{')
        .add(b'|')
        .add(b'}');

    path.split('/')
        .map(|component| utf8_percent_encode(component, PATH_SEGMENT).to_string())
        .collect::<Vec<_>>()
        .join("/")
}

/// Decodes percent-encoded characters in a Notion link path.
fn decode_link_path(path: &str) -> Result<String, ImportError> {
    let decoded = percent_encoding::percent_decode_str(path);

    let decoded = decoded
        .decode_utf8()
        .map_err(|_| ImportError::InvalidPath(PathBuf::from(path)))?;

    Ok(decoded.into_owned())
}

/// Resolves a relative Notion link against the file containing it.
fn resolve_link_source_path(source_path: &Path, link_path: &str) -> Option<PathBuf> {
    let target = Path::new(link_path);

    if target.is_absolute() || link_path.is_empty() {
        return None;
    }

    let parent = source_path.parent().unwrap_or(Path::new(""));
    let joined = parent.join(target);

    let mut resolved = PathBuf::new();

    for component in joined.components() {
        match component {
            Component::Normal(part) => resolved.push(part),

            Component::CurDir => {}

            Component::ParentDir => {
                // Don't allow the link to escape the export folder.
                if !resolved.pop() {
                    return None;
                }
            }

            _ => return None,
        }
    }

    Some(resolved)
}

/// Extracts the visible text from a Markdown link label.
fn link_label_text(events: &[Event<'_>]) -> String {
    let mut label = String::new();

    for event in events {
        match event {
            Event::Text(text) | Event::Code(text) => {
                label.push_str(text);
            }
            Event::SoftBreak | Event::HardBreak => {
                label.push(' ');
            }
            _ => {}
        }
    }

    label.trim().to_string()
}

/// Converts internal Notion Markdown page links into Noura wikilinks.
fn rewrite_markdown_links(
    markdown: &str,
    source_path: &Path,
    source_output_path: &str,
    original_to_output: &HashMap<PathBuf, String>,
    link_targets: &LinkTargets,
) -> Result<String, ImportError> {
    let body_start = workspace_format::body_start(markdown);
    let body = &markdown[body_start..];

    let mut replacements: Vec<(Range<usize>, String)> = Vec::new();
    let mut current_link: Option<(Range<usize>, String, Vec<Event<'_>>, bool)> = None;
    for (event, range) in Parser::new_ext(body, Options::all()).into_offset_iter() {
        match event {
            Event::Start(Tag::Link { dest_url, .. }) => {
                current_link = Some((range, dest_url.into_string(), Vec::new(), false));
            }

            Event::Start(Tag::Image { dest_url, .. }) => {
                current_link = Some((range, dest_url.into_string(), Vec::new(), true));
            }

            Event::End(end @ (pulldown_cmark::TagEnd::Link | pulldown_cmark::TagEnd::Image)) => {
                let is_image = matches!(end, pulldown_cmark::TagEnd::Image);

                let Some((range, destination, label_events, tracked_as_image)) =
                    current_link.take()
                else {
                    continue;
                };

                debug_assert_eq!(is_image, tracked_as_image);

                let (link_path, fragment) = match destination.split_once('#') {
                    Some((path, fragment)) => (path, Some(fragment)),
                    None => (destination.as_str(), None),
                };

                let decoded_path = decode_link_path(link_path)?;

                let Some(source_target) = resolve_link_source_path(source_path, &decoded_path)
                else {
                    continue;
                };

                let Some(output_target) = original_to_output.get(&source_target) else {
                    continue;
                };
                if tracked_as_image
                    || Path::new(output_target).extension() != Some(std::ffi::OsStr::new("md"))
                {
                    let relative_path = encode_output_path(&relative_output_path(
                        source_output_path,
                        output_target,
                    ));

                    let new_destination = match fragment {
                        Some(fragment) => format!("{relative_path}#{fragment}"),
                        None => relative_path,
                    };

                    let raw_link = &body[range.clone()];

                    if let Some(destination_start) = raw_link.rfind(&destination) {
                        let start = body_start + range.start + destination_start;
                        let end = start + destination.len();

                        replacements.push((start..end, new_destination));
                    }

                    continue;
                }

                let target = link_targets.link_for(source_output_path, output_target);

                let fragment = fragment
                    .map(|fragment| format!("#{fragment}"))
                    .unwrap_or_default();

                let label = link_label_text(&label_events);

                let in_table =
                    workspace_format::links::in_table(markdown, body_start + range.start);

                let target_title = Path::new(output_target)
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("");

                let replacement = if label.is_empty() || label == target_title {
                    format!("[[{target}{fragment}]]")
                } else if in_table {
                    format!(r"[[{target}{fragment}\|{label}]]")
                } else {
                    format!("[[{target}{fragment}|{label}]]")
                };

                replacements.push((
                    body_start + range.start..body_start + range.end,
                    replacement,
                ));
            }

            _ => {
                if let Some((_, _, label_events, _)) = current_link.as_mut() {
                    label_events.push(event);
                }
            }
        }
    }

    let mut result = markdown.to_owned();

    // Replace from the end so earlier byte positions remain valid.
    for (range, replacement) in replacements.into_iter().rev() {
        result.replace_range(range, &replacement);
    }

    Ok(result)
}

/// Removes a trailing Notion ID from a filename or folder name.
fn strip_notion_id(name: &str) -> String {
    let dot = name.rfind('.');
    let space = name.rfind(' ');

    let (stem, extension) = match (dot, space) {
        (Some(dot), Some(space)) if dot > space => (&name[..dot], Some(&name[dot + 1..])),
        _ => (name, None),
    };

    let (stem, suffix) = match stem.strip_suffix("_all") {
        Some(stem) => (stem, "_all"),
        None => (stem, ""),
    };

    let Some((title, id)) = stem.rsplit_once(' ') else {
        return name.to_string();
    };

    if id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        match extension {
            Some(extension) => format!("{title}{suffix}.{extension}"),
            None => format!("{title}{suffix}"),
        }
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_percent_encoded_link_path() {
        assert_eq!(
            decode_link_path("Import%20test/test1%20page.md").unwrap(),
            "Import test/test1 page.md"
        );
    }

    #[test]
    fn rejects_invalid_utf8_in_link_path() {
        assert!(decode_link_path("Notes%FF.md").is_err());
    }

    #[test]
    fn resolves_relative_link_paths() {
        let source = Path::new("Import test/test1.md");

        assert_eq!(
            resolve_link_source_path(source, "test2 page.md"),
            Some(PathBuf::from("Import test/test2 page.md"))
        );

        assert_eq!(
            resolve_link_source_path(source, "../Another page.md"),
            Some(PathBuf::from("Another page.md"))
        );
    }

    #[test]
    fn builds_relative_output_paths() {
        assert_eq!(
            relative_output_path("Notes/Index.md", "Notes/Guide.md"),
            "Guide.md"
        );

        assert_eq!(
            relative_output_path("Notes/Index.md", "Assets/Image.png"),
            "../Assets/Image.png"
        );

        assert_eq!(
            relative_output_path("Index.md", "Notes/Guide.md"),
            "Notes/Guide.md"
        );
    }

    #[test]
    fn encodes_output_path_components_for_markdown_urls() {
        assert_eq!(
            encode_output_path("Folder Name/C# Guide 100%.md"),
            "Folder%20Name/C%23%20Guide%20100%25.md"
        );
    }
    #[test]
    fn rewrites_links_to_cleaned_non_markdown_files() {
        let markdown = concat!(
            "[**Terms you should know**](Folder/Terms%20you%20should%20know%20",
            "25bc49bc2a4a47ca8c75d41a26342ff2.csv)\n"
        );

        let source_path = Path::new("Index.md");

        let original_to_output = HashMap::from([(
            PathBuf::from("Folder/Terms you should know 25bc49bc2a4a47ca8c75d41a26342ff2.csv"),
            "Folder/Terms you should know.csv".to_string(),
        )]);

        let link_targets = LinkTargets::new(["Index.md"]);

        let result = rewrite_markdown_links(
            markdown,
            source_path,
            "Index.md",
            &original_to_output,
            &link_targets,
        )
        .unwrap();

        assert_eq!(
            result,
            "[**Terms you should know**](Folder/Terms%20you%20should%20know.csv)\n"
        );
    }

    #[test]
    fn rejects_link_paths_that_escape_export_folder() {
        let source = Path::new("Import test/test1.md");

        assert_eq!(resolve_link_source_path(source, "../../outside.md"), None);
    }

    #[test]
    fn strips_notion_id() {
        assert_eq!(
            strip_notion_id("test1 443ecdc717f580189ef8fe6b9c6b0b56.md"),
            "test1.md"
        );

        assert_eq!(
            strip_notion_id("Terms you should know 25bc49bc2a4a47ca8c75d41a26342ff2_all.csv"),
            "Terms you should know_all.csv"
        );

        assert_eq!(
            strip_notion_id("Terms you should know 25bc49bc2a4a47ca8c75d41a26342ff2.csv"),
            "Terms you should know.csv"
        );

        assert_eq!(strip_notion_id("AVATAR.png"), "AVATAR.png");

        assert_eq!(strip_notion_id("Project 123.md"), "Project 123.md");
    }
    #[test]
    fn strips_notion_id_from_folder_name() {
        assert_eq!(
            strip_notion_id("Import test 443ecdc717f58057ab96c0e3b1517edd"),
            "Import test"
        );
    }

    #[test]
    fn preserves_dots_in_folder_names() {
        assert_eq!(
            strip_notion_id("Project.v1 443ecdc717f58057ab96c0e3b1517edd"),
            "Project.v1"
        );
    }
    #[test]
    fn detects_output_path_collision() {
        let folder = tempfile::tempdir().unwrap();

        fs::write(folder.path().join("Notes.md"), "First note").unwrap();

        fs::write(
            folder
                .path()
                .join("Notes 443ecdc717f580189ef8fe6b9c6b0b56.md"),
            "Second note",
        )
        .unwrap();

        let result = import_notion_export(folder.path());

        assert!(matches!(
            result,
            Err(ImportError::OutputPathCollision(path)) if path == "Notes.md"
        ));
    }
    #[test]
    fn imports_files_with_cleaned_paths_and_preserved_content() {
        let folder = tempfile::tempdir().unwrap();

        let nested = folder
            .path()
            .join("Projects 443ecdc717f580189ef8fe6b9c6b0b56");

        fs::create_dir(&nested).unwrap();

        fs::write(
            nested.join("Notes 443ecdc717f580189ef8fe6b9c6b0b56.md"),
            "Hello from Notion!",
        )
        .unwrap();

        let files = import_notion_export(folder.path()).unwrap();

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "Projects/Notes.md");
        assert_eq!(files[0].content, b"Hello from Notion!");
    }

    #[test]
    fn rewrites_internal_links_but_preserves_external_links_and_images() {
        let markdown = concat!(
            "[test2](test2%20443ecdc717f58075b9e1e3b9035631c4.md)\n\n",
            "[**Read the guide**](test2%20443ecdc717f58075b9e1e3b9035631c4.md)\n\n",
            "[Jump to beds](test2%20443ecdc717f58075b9e1e3b9035631c4.md#Beds)\n\n",
            "[Google](https://google.com)\n\n",
            "![Image](test2/image.jpg)\n",
            "![Renamed image](test2/ColorWall-nrw7v7%201234567890abcdef1234567890abcdef.jpg)\n"
        );

        let source_path = Path::new("Import test/test1 443ecdc717f580189ef8fe6b9c6b0b56.md");

        let source_output_path = "Import test/test1.md";

        let original_to_output = HashMap::from([
            (
                PathBuf::from("Import test/test2 443ecdc717f58075b9e1e3b9035631c4.md"),
                "Import test/test2.md".to_string(),
            ),
            (
                PathBuf::from(
                    "Import test/test2/ColorWall-nrw7v7 1234567890abcdef1234567890abcdef.jpg",
                ),
                "Import test/test2/ColorWall-nrw7v7.jpg".to_string(),
            ),
        ]);

        let link_targets = LinkTargets::new(["Import test/test1.md", "Import test/test2.md"]);

        let result = rewrite_markdown_links(
            markdown,
            source_path,
            source_output_path,
            &original_to_output,
            &link_targets,
        )
        .unwrap();

        assert!(result.contains("[[test2]]"));
        assert!(result.contains("[[test2|Read the guide]]"));
        assert!(result.contains("[[test2#Beds|Jump to beds]]"));
        assert!(result.contains("[Google](https://google.com)"));
        assert!(result.contains("![Image](test2/image.jpg)"));
        assert!(result.contains("![Renamed image](test2/ColorWall-nrw7v7.jpg)"));
    }

    #[test]
    fn preserves_links_that_contain_images() {
        let markdown = "[![Preview](image.png)](Guide.md)";

        let source_path = Path::new("Index.md");

        let original_to_output =
            HashMap::from([(PathBuf::from("Guide.md"), "Guide.md".to_string())]);

        let link_targets = LinkTargets::new(["Index.md", "Guide.md"]);

        let result = rewrite_markdown_links(
            markdown,
            source_path,
            "Index.md",
            &original_to_output,
            &link_targets,
        )
        .unwrap();

        assert_eq!(result, "[![Preview](image.png)](Guide.md)");
    }

    #[test]
    fn escapes_alias_separator_inside_markdown_tables() {
        let markdown = concat!(
            "| Page | Description |\n",
            "| --- | --- |\n",
            "| [Read this](Guide.md) | A description |\n",
        );

        let source_path = Path::new("Index.md");

        let original_to_output =
            HashMap::from([(PathBuf::from("Guide.md"), "Guide.md".to_string())]);

        let link_targets = LinkTargets::new(["Index.md", "Guide.md"]);

        let result = rewrite_markdown_links(
            markdown,
            source_path,
            "Index.md",
            &original_to_output,
            &link_targets,
        )
        .unwrap();

        assert!(result.contains(r"[[Guide\|Read this]]"));
    }

    #[test]
    fn rewrites_links_to_duplicate_titles_using_full_paths() {
        let markdown = concat!(
            "[Project note](Projects/Untitled%20aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.md)\n",
            "[Archived note](Archive/Untitled%20bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.md)\n",
        );

        let source_path = Path::new("Index 11111111111111111111111111111111.md");

        let original_to_output = HashMap::from([
            (
                PathBuf::from("Projects/Untitled aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.md"),
                "Projects/Untitled.md".to_string(),
            ),
            (
                PathBuf::from("Archive/Untitled bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.md"),
                "Archive/Untitled.md".to_string(),
            ),
        ]);

        let link_targets =
            LinkTargets::new(["Index.md", "Projects/Untitled.md", "Archive/Untitled.md"]);

        let result = rewrite_markdown_links(
            markdown,
            source_path,
            "Index.md",
            &original_to_output,
            &link_targets,
        )
        .unwrap();

        assert!(result.contains("[[Projects/Untitled|Project note]]"));
        assert!(result.contains("[[Archive/Untitled|Archived note]]"));
    }
}
