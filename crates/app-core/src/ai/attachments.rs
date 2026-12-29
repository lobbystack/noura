//! The files you attach to a message before you send it. They wait here,
//! in memory: a file's path, or the bytes of what you pasted. Nothing
//! reaches the workspace until you send, so removing one, or never
//! sending, leaves nothing behind.
//!
//! Sending copies each outside file into the chat's `files` folder and
//! ends the message with an embed of each file, in the order you added
//! them. A file already in the workspace is linked where it is. When a
//! file can't be copied, or the message doesn't go out, the copies made
//! for it are taken back and the attachments stay for another try.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use local_core::{ChatFile, ChatFileSource, WorkspaceEngine};
use plugin_host::{AiAttachment, AiAttachmentKind, AiRequest, AiRun, ServiceError};
use workspace_format::{
    chat_files::{attachment_link, chat_file_name},
    orb,
};

use super::{Ai, lock, orbs};
use crate::{AppError, FileKind};

/// The most files one message attaches, and the most images one sends.
pub const MAX_ATTACHMENTS: usize = 20;

/// A file attached to the message you're writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatAttachment {
    /// Names it for [`crate::App::remove_attachment`].
    pub id: String,
    /// The name its chip shows: its own in the workspace, or the one its
    /// copy asks for.
    pub name: String,
    pub kind: FileKind,
    /// Its size in bytes when you attached it.
    pub size: u64,
}

/// Where an attached file's bytes are until you send.
#[derive(Clone)]
enum Source {
    /// Outside the workspace, at this absolute path.
    Outside(PathBuf),
    /// Pasted.
    Bytes(Arc<[u8]>),
    /// In the workspace, at this workspace path.
    Workspace(String),
}

#[derive(Clone)]
struct Draft {
    /// The plugin whose composer holds it.
    plugin: String,
    /// Where that composer sends, as [`Ai::draft_key`] names it.
    to: String,
    shown: ChatAttachment,
    source: Source,
}

/// The unsent attachments of every composer.
#[derive(Default)]
pub(super) struct Drafts {
    files: Vec<Draft>,
    /// Where each composer attaches, by its plugin and its node ID.
    composers: std::collections::HashMap<(String, String), String>,
    /// How many files were attached so far, for their IDs.
    count: u64,
    /// Goes up each time `files` changes.
    version: u64,
}

impl Drafts {
    pub(super) fn clear(&mut self) {
        self.files.clear();
        self.composers.clear();
        self.version += 1;
    }
}

/// The chat a message goes to.
enum Chat<'a> {
    /// The chat with this ID, which may have no files yet.
    Id(&'a str),
    /// The thread of the Orb with this ID, which may not exist yet.
    Orb(&'a str),
}

impl Ai {
    /// The composer `composer` of the plugin `plugin` attaches files to
    /// messages to `to`, from now on.
    pub(super) fn attach_to(&self, plugin: &str, composer: &str, to: &str) {
        lock(&self.drafts)
            .composers
            .insert((plugin.to_owned(), composer.to_owned()), to.to_owned());
    }

    /// Where the composer `composer` of `plugin` attaches files, once the
    /// plugin said so.
    pub(crate) fn attaches_to(&self, plugin: &str, composer: &str) -> Option<String> {
        lock(&self.drafts)
            .composers
            .get(&(plugin.to_owned(), composer.to_owned()))
            .cloned()
    }

    /// The name unsent attachments to `to`, a chat or an Orb, are kept
    /// under. An Orb's thread goes by its Orb, and a chat without files
    /// yet by the default Orb, so attachments follow a new chat once it
    /// has an ID.
    fn draft_key(&self, to: &str) -> Result<String, ServiceError> {
        if to == orb::DEFAULT_ORB_ID {
            return Ok(to.to_owned());
        }
        if let Some((orb, _)) = self.new_thread(to) {
            return Ok(orb);
        }
        if lock(&self.state).new_chats.contains(to) {
            return Ok(orb::DEFAULT_ORB_ID.to_owned());
        }
        let engine = self.engine()?;
        let chats = engine.list_chats().map_err(super::service_error)?;
        if let Some(chat) = chats.into_iter().find(|chat| chat.id == to) {
            return Ok(chat
                .orb_id
                .filter(|orb| orb != orb::DEFAULT_ORB_ID)
                .unwrap_or(chat.id));
        }
        orbs::read(&engine, to).map(|orb| orb.id)
    }

    fn drafts_for(&self, plugin: &str, to: &str) -> Result<Vec<Draft>, ServiceError> {
        // Drawing asks often, and mostly nothing is attached.
        if lock(&self.drafts).files.is_empty() {
            return Ok(Vec::new());
        }
        let key = self.draft_key(to)?;
        Ok(lock(&self.drafts)
            .files
            .iter()
            .filter(|draft| draft.plugin == plugin && draft.to == key)
            .cloned()
            .collect())
    }

    /// Goes up each time a file is attached, removed or sent.
    pub(crate) fn attachments_version(&self) -> u64 {
        lock(&self.drafts).version
    }

    /// Whether a run of `to`, a chat or an Orb, may read the file at a
    /// path: its Orb's `reads`, looked up once, and every file for a plain
    /// chat. Files attached to chats are left to the caller.
    pub(crate) fn readable(&self, to: &str) -> orbs::Readable {
        let orb = self
            .draft_key(to)
            .ok()
            .filter(|key| key != orb::DEFAULT_ORB_ID && key.starts_with("orb_"));
        orb.and_then(|orb| {
            let engine = self.engine().ok()?;
            let orb = orbs::read(&engine, &orb).ok()?;
            Some(orbs::Readable::of(&engine, &orb))
        })
        .unwrap_or_default()
    }

    /// The files attached to the message you're writing to `to` in a
    /// composer of `plugin`, in the order you added them.
    pub(crate) fn attached(
        &self,
        plugin: &str,
        to: &str,
    ) -> Result<Vec<ChatAttachment>, ServiceError> {
        Ok(self
            .drafts_for(plugin, to)?
            .into_iter()
            .map(|draft| draft.shown)
            .collect())
    }

    /// Attach the file at the absolute path `path` to the message you're
    /// writing to `to`. It's only looked at: sending copies it.
    pub(crate) fn attach_file(
        &self,
        plugin: &str,
        to: &str,
        path: &Path,
    ) -> Result<ChatAttachment, AppError> {
        let engine = self.engine().map_err(refused)?;
        let size = ChatFileSource::Path(path).check();
        if let Some(inside) = inside(&engine, path) {
            let size = std::fs::symlink_metadata(path).map_or(0, |metadata| metadata.len());
            let name = inside.rsplit('/').next().unwrap_or(&inside).to_owned();
            return self.attach(plugin, to, name, size, Source::Workspace(inside));
        }
        let size = size.map_err(core_refused)?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = chat_file_name(&name);
        self.attach(plugin, to, name, size, Source::Outside(path.to_owned()))
    }

    /// Attach `bytes`, such as a pasted picture, as `name`.
    pub(crate) fn attach_bytes(
        &self,
        plugin: &str,
        to: &str,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<ChatAttachment, AppError> {
        let size = ChatFileSource::Bytes(&bytes)
            .check()
            .map_err(core_refused)?;
        let source = Source::Bytes(bytes.into());
        self.attach(plugin, to, chat_file_name(name), size, source)
    }

    fn attach(
        &self,
        plugin: &str,
        to: &str,
        name: String,
        size: u64,
        source: Source,
    ) -> Result<ChatAttachment, AppError> {
        let key = self.draft_key(to).map_err(refused)?;
        let mut drafts = lock(&self.drafts);
        let mut held = 0;
        for draft in &drafts.files {
            if draft.plugin != plugin || draft.to != key {
                continue;
            }
            held += 1;
            // The same file twice is one attachment.
            let same = match (&draft.source, &source) {
                (Source::Outside(known), Source::Outside(path)) => known == path,
                (Source::Workspace(known), Source::Workspace(path)) => known == path,
                (Source::Bytes(known), Source::Bytes(bytes)) => known == bytes,
                _ => false,
            };
            if same {
                return Ok(draft.shown.clone());
            }
        }
        if held == MAX_ATTACHMENTS {
            return Err(AppError::new(
                "too_many_attachments",
                "A message takes up to 20 files. Send these, then attach the rest.",
            ));
        }
        drafts.count += 1;
        drafts.version += 1;
        let shown = ChatAttachment {
            id: format!("attachment-{}", drafts.count),
            kind: FileKind::from_path(&name),
            name,
            size,
        };
        drafts.files.push(Draft {
            plugin: plugin.to_owned(),
            to: key,
            shown: shown.clone(),
            source,
        });
        drop(drafts);
        self.redraw(plugin);
        Ok(shown)
    }

    /// Take the attachment `id` off the message you're writing. The file
    /// itself stays where it is.
    pub(crate) fn remove_attachment(&self, plugin: &str, id: &str) {
        let mut drafts = lock(&self.drafts);
        drafts
            .files
            .retain(|draft| draft.plugin != plugin || draft.shown.id != id);
        drafts.version += 1;
        drop(drafts);
        self.redraw(plugin);
    }

    /// The bytes of the unsent attachment `id` of `plugin`, when it's an
    /// image small enough to show.
    pub(crate) fn attachment_picture(&self, plugin: &str, id: &str) -> Option<Arc<[u8]>> {
        let draft = lock(&self.drafts)
            .files
            .iter()
            .find(|draft| draft.plugin == plugin && draft.shown.id == id)
            .cloned()?;
        let limit = crate::MAX_IMAGE_BYTES.unsigned_abs();
        if draft.shown.kind != FileKind::Image || draft.shown.size > limit {
            return None;
        }
        let path = match draft.source {
            Source::Bytes(bytes) => return Some(bytes),
            Source::Outside(path) => path,
            Source::Workspace(path) => {
                self.engine().ok()?.validated_file_path(&path, limit).ok()?
            }
        };
        let size = ChatFileSource::Path(&path).check().ok()?;
        (size <= limit).then(|| std::fs::read(path).ok().map(Arc::from))?
    }

    // Sending.

    /// Send `request`, with the files attached to it in a composer of
    /// `plugin`.
    pub(super) fn send_with_files(
        self: &Arc<Self>,
        plugin: &str,
        mut request: AiRequest,
    ) -> Result<AiRun, ServiceError> {
        let drafts = self.drafts_for(plugin, &request.chat)?;
        let (chat, message) = (request.chat.clone(), request.message.clone());
        self.with_files(drafts, Chat::Id(&chat), &message, |message| {
            request.message = message.to_owned();
            self.send(plugin, request)
        })
    }

    /// [`Self::send_with_files`], to the run that works in the chat when
    /// one does.
    pub(super) fn send_along_with_files(
        self: &Arc<Self>,
        plugin: &str,
        mut request: AiRequest,
    ) -> Result<AiRun, ServiceError> {
        let drafts = self.drafts_for(plugin, &request.chat)?;
        let (chat, message) = (request.chat.clone(), request.message.clone());
        self.with_files(drafts, Chat::Id(&chat), &message, |message| {
            request.message = message.to_owned();
            self.send_along(plugin, request)
        })
    }

    /// Send `message` to the Orb `id`, with the files attached to it.
    pub(super) fn send_to_orb_with_files(
        self: &Arc<Self>,
        plugin: &str,
        id: &str,
        message: &str,
    ) -> Result<AiRun, ServiceError> {
        let drafts = self.drafts_for(plugin, id)?;
        self.with_files(drafts, Chat::Orb(id), message, |message| {
            self.send_to_orb(plugin, id, message)
        })
    }

    /// Start a run of the Orb `orb` at `place` with `message` and the
    /// files attached to it.
    pub(super) fn start_run_with_files(
        self: &Arc<Self>,
        plugin: &str,
        orb: &str,
        message: &str,
        place: &str,
    ) -> Result<AiRun, ServiceError> {
        let drafts = self.drafts_for(plugin, orb)?;
        if drafts.is_empty() {
            return self.start_run(plugin, orb, message, place);
        }
        if orb != orb::DEFAULT_ORB_ID {
            return self.with_files(drafts, Chat::Orb(orb), message, |message| {
                self.start_run(plugin, orb, message, place)
            });
        }
        let chat = self.create_chat()?.id;
        let started = self.with_files(drafts, Chat::Id(&chat), message, |message| {
            self.start_run_in(plugin, orb, message, place, Some(chat.clone()))
        });
        if started.is_err() {
            lock(&self.state).new_chats.remove(&chat);
        }
        started
    }

    /// Copy the files `drafts` into `chat`, call `send` with `message` and
    /// a link to each, and forget them once the message is written. When it
    /// isn't, take the copies back and keep the drafts.
    fn with_files(
        &self,
        drafts: Vec<Draft>,
        chat: Chat<'_>,
        message: &str,
        send: impl FnOnce(&str) -> Result<AiRun, ServiceError>,
    ) -> Result<AiRun, ServiceError> {
        if drafts.is_empty() {
            return send(message);
        }
        let engine = self.engine()?;
        // Every file is looked at first, so one that's gone stops the
        // message before anything is copied.
        for draft in &drafts {
            draft.check(&engine)?;
        }
        let (chat, folder) = self.folder_for(&engine, chat, message, &drafts)?;
        // The chat's mark comes before the copies do.
        let mut restricted = Vec::new();
        for draft in &drafts {
            if let Source::Workspace(path) = &draft.source {
                local_core::merge_sources(&mut restricted, &engine.sources_of(path));
            }
        }
        engine
            .keep_here(&folder, local_core::WHOLE_FOLDER, None, &restricted)
            .map_err(super::service_error)?;
        let mut copies: Vec<ChatFile> = Vec::new();
        let mut links: Vec<String> = Vec::new();
        for draft in &drafts {
            match draft.place(&engine, &folder) {
                Ok(Placed::Linked(path)) => links.push(attachment_link(&path)),
                Ok(Placed::Copied(copy)) => {
                    links.push(attachment_link(&copy.relative_path));
                    copies.push(copy);
                }
                Err(error) => {
                    engine.take_back_chat_files(&folder, &copies);
                    return Err(error);
                }
            }
        }
        let full = with_links(message, &links);
        // A call can fail after it wrote the message, whose links then
        // need the copies. The chat may hold the same words from before.
        let said = || {
            engine.read_chat(&chat).map_or(0, |read| {
                let same = |text: &str| text.trim() == full.trim();
                let messages = read.messages.iter();
                messages.filter(|message| same(&message.content)).count()
            })
        };
        let before = said();
        let sent = send(&full);
        let written = sent.as_ref().is_ok_and(|run| run.message_written) || said() > before;
        if !written {
            engine.take_back_chat_files(&folder, &copies);
            // The chat may have its files now, without the message.
            if let Ok(key) = self.draft_key(&chat) {
                let mut held = lock(&self.drafts);
                held.version += 1;
                for draft in &mut held.files {
                    if drafts.iter().any(|sent| sent.shown.id == draft.shown.id) {
                        draft.to.clone_from(&key);
                    }
                }
            }
            return sent;
        }
        let mut held = lock(&self.drafts);
        held.version += 1;
        held.files
            .retain(|draft| !drafts.iter().any(|sent| sent.shown.id == draft.shown.id));
        drop(held);
        sent
    }

    /// The ID and the folder of `chat`, for `message` with `drafts`. A
    /// chat without files yet gets the folder its first message gives it,
    /// and an Orb without a thread the ID of the one it starts.
    fn folder_for(
        &self,
        engine: &WorkspaceEngine,
        chat: Chat<'_>,
        message: &str,
        drafts: &[Draft],
    ) -> Result<(String, String), ServiceError> {
        let chat = match chat {
            Chat::Id(id) => id.to_owned(),
            Chat::Orb(id) => {
                let orb = orbs::read(engine, id)?;
                self.thread_for(engine, &orb)?
            }
        };
        let folder = if lock(&self.state).new_chats.contains(&chat) {
            let title = self.new_thread(&chat).map_or_else(
                || {
                    // As the message will read: a title takes a link's file
                    // name when the message holds nothing else.
                    let links: Vec<String> = drafts
                        .iter()
                        .map(|draft| attachment_link(&draft.shown.name))
                        .collect();
                    super::chat_title(&with_links(message, &links))
                },
                |(_, title)| title,
            );
            engine.new_chat_folder(&chat, &title)
        } else {
            engine.chat_folder(&chat)
        };
        Ok((chat, folder.map_err(super::service_error)?))
    }
}

/// Where a sent attachment is.
enum Placed {
    /// In the workspace all along, at this path.
    Linked(String),
    Copied(ChatFile),
}

impl Draft {
    /// Fail when the file can't be sent anymore.
    fn check(&self, engine: &WorkspaceEngine) -> Result<(), ServiceError> {
        let checked = match &self.source {
            Source::Outside(path) => ChatFileSource::Path(path).check().map(|_| ()),
            Source::Bytes(bytes) => ChatFileSource::Bytes(bytes).check().map(|_| ()),
            Source::Workspace(path) => match engine.validated_file_path(path, u64::MAX) {
                Ok(_) => Ok(()),
                Err(error) if error.code == "file_not_downloaded" => Ok(()),
                Err(_) => {
                    return Err(self.failed("chat_file_missing"));
                }
            },
        };
        checked.map_err(|error| self.explain(&error))
    }

    /// Put the file where a message to the chat in `folder` links it.
    fn place(&self, engine: &WorkspaceEngine, folder: &str) -> Result<Placed, ServiceError> {
        let copied = match &self.source {
            Source::Outside(path) => {
                engine.attach_chat_file(folder, &self.shown.name, ChatFileSource::Path(path))
            }
            Source::Bytes(bytes) => {
                engine.attach_chat_file(folder, &self.shown.name, ChatFileSource::Bytes(bytes))
            }
            Source::Workspace(path) => match engine.chat_holding(path) {
                // This chat's runs can't read a file another chat holds.
                Some(holder) if holder != folder => {
                    let held = engine.root().join(path);
                    engine.attach_chat_file(folder, &self.shown.name, ChatFileSource::Path(&held))
                }
                _ => return Ok(Placed::Linked(path.clone())),
            },
        };
        copied
            .map(Placed::Copied)
            .map_err(|error| self.explain(&error))
    }

    fn explain(&self, error: &local_core::CoreError) -> ServiceError {
        self.failed(&error.code)
    }

    /// Why this file didn't go out, for the error `code`, and what to do.
    fn failed(&self, code: &str) -> ServiceError {
        let name = &self.shown.name;
        ServiceError::Failed(match code {
            "chat_file_missing" => {
                format!("“{name}” is no longer where it was. Remove it, or attach it again.")
            }
            "chat_file_too_large" => {
                format!("“{name}” is over 50 MB. Remove it, or attach a smaller file.")
            }
            "chat_file_ignored" => {
                format!(
                    "This workspace ignores files like “{name}”. Remove it to send your message."
                )
            }
            "chat_file_not_a_file" => {
                format!("“{name}” isn't a file anymore. Remove it, or attach it again.")
            }
            "chat_file_unreadable" => {
                format!("“{name}” can't be read. Remove it, or attach it again.")
            }
            code => {
                tracing::warn!(%code, "an attached file wasn't copied");
                format!(
                    "“{name}” couldn't be copied to the workspace. Remove it, or attach it again."
                )
            }
        })
    }
}

/// `message` with `links` after it, on a line of their own.
fn with_links(message: &str, links: &[String]) -> String {
    let links = links.join(" ");
    match message.trim() {
        "" => links,
        message => format!("{message}\n\n{links}"),
    }
}

/// The workspace path of the file at `path`, when it's a file the
/// workspace shows. One it hides, or a link, counts as outside.
fn inside(engine: &WorkspaceEngine, path: &Path) -> Option<String> {
    // Its folder, not the file, so a link stays one.
    let folder = path.parent()?.canonicalize().ok()?;
    let root = engine.root().canonicalize().ok()?;
    let relative = folder.join(path.file_name()?);
    let relative = relative
        .strip_prefix(root)
        .ok()?
        .iter()
        .map(|part| part.to_str())
        .collect::<Option<Vec<_>>>()?
        .join("/");
    let shown = matches!(engine.is_visible_file(&relative), Ok(true))
        && match engine.validated_file_path(&relative, u64::MAX) {
            Ok(_) => true,
            Err(error) => error.code == "file_not_downloaded",
        };
    shown.then_some(relative)
}

fn refused(error: ServiceError) -> AppError {
    AppError::new("attachment_refused", super::service_message(&error))
}

/// What a plugin sees of `attachment`.
pub(super) fn public(attachment: ChatAttachment) -> AiAttachment {
    AiAttachment {
        name: attachment.name,
        kind: match attachment.kind {
            FileKind::Image => AiAttachmentKind::Image,
            FileKind::Pdf => AiAttachmentKind::Pdf,
            FileKind::Markdown => AiAttachmentKind::Markdown,
            _ => AiAttachmentKind::Other,
        },
        size: attachment.size,
    }
}

fn core_refused(error: local_core::CoreError) -> AppError {
    AppError::new(&error.code, error.message)
}
