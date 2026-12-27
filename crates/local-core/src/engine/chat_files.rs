//! The files you attach to a chat from outside the workspace: durable
//! copies in the `files` folder of the chat's folder.

use std::io::Read;

use workspace_format::chat_files::{CHAT_FILES_FOLDER, chat_file_name, chat_of_file};

use super::*;

/// The largest file a chat takes from outside the workspace, in bytes.
pub const MAX_CHAT_FILE_BYTES: u64 = 50 * 1024 * 1024;

const OPERATION: &str = "chat_attach";

/// What a file attached to a chat holds.
#[derive(Debug, Clone, Copy)]
pub enum ChatFileSource<'a> {
    /// The bytes of the file at this absolute path.
    Path(&'a Path),
    /// These bytes, such as a pasted picture's.
    Bytes(&'a [u8]),
}

impl ChatFileSource<'_> {
    /// The source's size, once it can be attached: a file that is there,
    /// is no link, folder or device, and fits in [`MAX_CHAT_FILE_BYTES`].
    /// Fails with `chat_file_missing`, `chat_file_not_a_file`,
    /// `chat_file_unreadable` or `chat_file_too_large`.
    pub fn check(&self) -> Result<u64> {
        self.open().map(|(size, _)| size)
    }

    fn open(&self) -> Result<(u64, Box<dyn Read + '_>)> {
        let (size, reader): (u64, Box<dyn Read + '_>) = match self {
            Self::Bytes(bytes) => (
                u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                Box::new(*bytes),
            ),
            Self::Path(path) => {
                // Looked at before it opens: opening a pipe would wait.
                let metadata = std::fs::symlink_metadata(path).map_err(unreadable)?;
                if !path.is_absolute() || !metadata.is_file() {
                    return Err(CoreError::validation(
                        "chat_file_not_a_file",
                        "Only a file can be attached to a chat",
                        OPERATION,
                    ));
                }
                let file = File::open(path).map_err(unreadable)?;
                let size = file.metadata().map_err(unreadable)?.len();
                (size, Box::new(file))
            }
        };
        if size > MAX_CHAT_FILE_BYTES {
            return Err(too_large());
        }
        Ok((size, reader))
    }
}

/// Where a file attached to a chat is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatFile {
    /// Its workspace path.
    pub relative_path: String,
    /// Whether this call wrote it. The chat may hold the same bytes
    /// already.
    pub created: bool,
}

/// A reader that fails once its source gives more than a chat takes, as a
/// file that grows during the copy does.
struct Limited<R> {
    source: R,
    left: u64,
    over: bool,
    failed: bool,
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self
            .source
            .read(buffer)
            .inspect_err(|error| self.failed = error.kind() != std::io::ErrorKind::Interrupted)?;
        match self.left.checked_sub(read as u64) {
            Some(left) => self.left = left,
            None => {
                self.over = true;
                return Err(std::io::Error::other("the file is too large"));
            }
        }
        Ok(read)
    }
}

impl WorkspaceEngine {
    /// The folder of the chat `id`, whose `files` folder holds what you
    /// attach to it.
    pub fn chat_folder(&self, id: &str) -> Result<String> {
        let path = self.chat_plan_path(id)?;
        Ok(path
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder)
            .to_owned())
    }

    /// Copy `source` into the chat folder `folder` as `files/<name>` and
    /// return where it is once its bytes are on disk. `folder` may not
    /// exist yet, as before a chat's first message.
    ///
    /// `name` is only a suggestion: [`chat_file_name`] makes it safe, and a
    /// name already taken gets a number, as `photo 1.png`. Nothing is ever
    /// overwritten. When the chat holds a file with the same name and
    /// bytes, that one is returned and nothing is written. A copy that fails leaves
    /// nothing behind.
    ///
    /// Fails as [`ChatFileSource::check`] does, and with
    /// `chat_file_ignored` when the workspace's Ignored files list would
    /// hide the copy.
    pub fn attach_chat_file(
        &self,
        folder: &str,
        name: &str,
        source: ChatFileSource<'_>,
    ) -> Result<ChatFile> {
        let (size, reader) = source.open()?;
        let files = if folder.is_empty() {
            CHAT_FILES_FOLDER.to_owned()
        } else {
            format!("{folder}/{CHAT_FILES_FOLDER}")
        };
        let directory = resolve_for_write(&self.root, &files, OPERATION)?;
        // Held until the index lists the copy, so no walk in between takes
        // it for another app's.
        let _changes = self.hold_changes();
        let taken = taken_names(&directory)?;
        if let Some(name) = self.same_bytes(&directory, name, size, source)? {
            return Ok(ChatFile {
                relative_path: format!("{files}/{name}"),
                created: false,
            });
        }
        let name = free_name(&chat_file_name(name), &taken);
        let relative_path = format!("{files}/{name}");
        if !self.is_visible_file(&relative_path)? {
            return Err(CoreError::validation(
                "chat_file_ignored",
                "This workspace's Ignored files list hides files like this one",
                OPERATION,
            ));
        }
        let mut reader = Limited {
            source: reader,
            left: MAX_CHAT_FILE_BYTES,
            over: false,
            failed: false,
        };
        let written = create_folders_in(&self.root, &directory, OPERATION)
            .and_then(|()| self.write_new_file(&relative_path, &mut reader, OPERATION));
        if let Err(error) = written {
            self.drop_empty_chat_folders(folder);
            return Err(if reader.over {
                too_large()
            } else if reader.failed {
                CoreError::validation(
                    "chat_file_unreadable",
                    "The file couldn't be read",
                    OPERATION,
                )
            } else {
                error
            });
        }
        self.reconcile_after_change(OPERATION, Some(std::slice::from_ref(&relative_path)));
        self.announce_own_change(&[&relative_path]);
        Ok(ChatFile {
            relative_path,
            created: true,
        })
    }

    /// Take back the copies `files` that [`Self::attach_chat_file`] just
    /// wrote to the chat folder `folder` for a message that didn't go out,
    /// with the folders they leave empty. The originals are where they
    /// were, so nothing goes to the trash.
    pub fn take_back_chat_files(&self, folder: &str, files: &[ChatFile]) {
        let _changes = self.hold_changes();
        let mut gone = Vec::new();
        for file in files.iter().filter(|file| file.created) {
            let path = &file.relative_path;
            let Some(rest) = path.strip_prefix(folder) else {
                continue;
            };
            if !rest.starts_with("/files/") {
                continue;
            }
            let Ok(target) = resolve_for_write(&self.root, path, OPERATION) else {
                continue;
            };
            self.expect_own_write(path, None);
            match std::fs::remove_file(&target) {
                Ok(()) => {
                    let _ = sync_parent(&target, OPERATION);
                    gone.push(path.clone());
                }
                Err(error) => {
                    self.forget_own_write(path);
                    tracing::warn!(%error, "a copy for a message that didn't go out stayed");
                }
            }
        }
        self.drop_empty_chat_folders(folder);
        if !gone.is_empty() {
            self.reconcile_after_change(OPERATION, Some(&gone));
            self.announce_own_change(&gone.iter().map(String::as_str).collect::<Vec<_>>());
        }
    }

    /// Whether the file at `path` is attached to a chat, and to which: the
    /// chat's folder. A chat's folder moved out of `Chats` still counts.
    pub fn chat_holding(&self, path: &str) -> Option<String> {
        // As the read checks take it, without `.` and doubled slashes. They
        // refuse a path this fails on.
        let path = crate::path::validate_relative(path, OPERATION).ok()?;
        let parts: Option<Vec<&str>> = path.iter().map(|part| part.to_str()).collect();
        let path = parts?.join("/");
        if let Some(chat) = chat_of_file(&path) {
            return Some(chat.to_owned());
        }
        // macOS and Windows open `Files` as `files`.
        let marker = format!("/{CHAT_FILES_FOLDER}/");
        path.to_ascii_lowercase()
            .match_indices(&marker)
            .map(|(at, _)| &path[..at])
            .find(|folder| {
                let chat = format!("{folder}/chat.md");
                self.read_raw_markdown(&chat).is_ok_and(|read| {
                    matches!(
                        workspace_format::parse_markdown(&chat, read.body.as_bytes()),
                        ParsedMarkdown::Managed(object) if object.object_type == "chat"
                    )
                })
            })
            .map(str::to_owned)
    }

    /// The name of the file in `directory` that holds what `source` does,
    /// `size` bytes, when one does.
    fn same_bytes(
        &self,
        directory: &Path,
        name: &str,
        size: u64,
        source: ChatFileSource<'_>,
    ) -> Result<Option<String>> {
        let wanted = chat_file_name(name);
        let Ok(entries) = std::fs::read_dir(directory) else {
            return Ok(None);
        };
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| {
                // One only the cloud holds would download to compare.
                std::fs::symlink_metadata(entry.path()).is_ok_and(|metadata| {
                    metadata.is_file() && metadata.len() == size && !is_dataless(&metadata)
                })
            })
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| !name.starts_with('.') && numbered(name, &wanted))
            .collect();
        names.sort();
        for name in names {
            let Ok(known) = File::open(directory.join(&name)) else {
                continue;
            };
            let (_, reader) = source.open()?;
            if equal(known, reader).map_err(unreadable)? {
                return Ok(Some(name));
            }
        }
        Ok(None)
    }

    /// Remove the chat folder `folder` and its `files` folder where they
    /// are empty, as after a first message that didn't go out.
    fn drop_empty_chat_folders(&self, folder: &str) {
        for relative in [format!("{folder}/{CHAT_FILES_FOLDER}"), folder.to_owned()] {
            let Ok(path) = resolve_for_write(&self.root, &relative, OPERATION) else {
                return;
            };
            // The mark of what it was about to hold goes with it.
            let only_a_mark = std::fs::read_dir(&path).is_ok_and(|entries| {
                let mut names = entries.flatten().map(|entry| entry.file_name());
                names.next().is_some_and(|name| name == here::HERE_FILE) && names.next().is_none()
            });
            if only_a_mark {
                let _ = std::fs::remove_file(path.join(here::HERE_FILE));
            }
            // It refuses a folder that holds anything.
            if path == self.root || std::fs::remove_dir(&path).is_err() {
                return;
            }
            let _ = sync_parent(&path, OPERATION);
        }
    }
}

/// The names in `directory` in lowercase, as macOS and Windows compare
/// them, those a cloud folder hasn't downloaded included.
fn taken_names(directory: &Path) -> Result<HashSet<String>> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(HashSet::new()),
        Err(error) => return Err(CoreError::io(error, OPERATION, None)),
    };
    Ok(entries
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            placeholder_target(&name).unwrap_or(&name).to_lowercase()
        })
        .collect())
}

/// `name`, or with the next free number before its extension.
fn free_name(name: &str, taken: &HashSet<String>) -> String {
    let (stem, extension) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    (0u32..)
        .map(|number| match number {
            0 => name.to_owned(),
            number => format!("{stem} {number}{extension}"),
        })
        .find(|name| !taken.contains(&name.to_lowercase()))
        .unwrap_or_else(|| name.to_owned())
}

/// Whether [`free_name`] could have made `name` from `wanted`.
fn numbered(name: &str, wanted: &str) -> bool {
    let (name, wanted) = (name.to_lowercase(), wanted.to_lowercase());
    let (stem, extension) = match wanted.rfind('.') {
        Some(dot) if dot > 0 => wanted.split_at(dot),
        _ => (wanted.as_str(), ""),
    };
    name == wanted
        || name
            .strip_prefix(stem)
            .and_then(|rest| rest.strip_suffix(extension))
            .and_then(|rest| rest.strip_prefix(' '))
            .is_some_and(|number| {
                !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
            })
}

/// Whether both readers give the same bytes.
fn equal(left: impl Read, right: impl Read) -> std::io::Result<bool> {
    let mut left = std::io::BufReader::new(left).bytes();
    let mut right = std::io::BufReader::new(right).bytes();
    loop {
        match (left.next().transpose()?, right.next().transpose()?) {
            (None, None) => return Ok(true),
            (left, right) if left != right => return Ok(false),
            _ => {}
        }
    }
}

fn unreadable(error: std::io::Error) -> CoreError {
    tracing::warn!(%error, "a file to attach can't be read");
    if error.kind() == std::io::ErrorKind::NotFound {
        CoreError::validation(
            "chat_file_missing",
            "The file is no longer where it was",
            OPERATION,
        )
    } else {
        CoreError::validation(
            "chat_file_unreadable",
            "The file couldn't be read",
            OPERATION,
        )
    }
}

fn too_large() -> CoreError {
    CoreError::validation(
        "chat_file_too_large",
        "A chat takes files up to 50 MB",
        OPERATION,
    )
}
