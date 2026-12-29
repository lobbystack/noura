//! What a chat's composer and its messages need around files: files to
//! attach, files to mention with `@`, and the files a sent message names.
//! Plugins draw the pages, and Noura the parts that touch files.

use std::{path::Path, sync::Arc};

use super::App;
use crate::{AppError, ChatAttachment, ChatMention, GalleryPreview, MessageFile, links::NoteLinks};

/// Where a chat's messages are, as far as their links go: no file sits
/// beside them.
const A_MESSAGE: &str = "Chats/chat/messages/day/message.md";

impl App {
    /// Where the composer with the node ID `composer`, on a page of the
    /// plugin `plugin`, attaches files: what the other calls here take as
    /// `to`. None for a composer that takes no files.
    pub fn composer_attaches_to(&self, plugin: &str, composer: &str) -> Option<String> {
        self.session.ai.attaches_to(plugin, composer)
    }

    /// Attach the file at the absolute path `path`, which you picked,
    /// dropped or pasted, to the message you're writing to `to`. A file in
    /// the workspace is linked, and one outside it copied to the chat's
    /// folder, both once you send: until then nothing is written. Attaching
    /// one twice keeps one.
    ///
    /// Fails with `chat_file_missing`, `chat_file_not_a_file` for a folder
    /// or a link, `chat_file_unreadable`, `chat_file_too_large` past 50 MB,
    /// or `too_many_attachments` past [`crate::MAX_ATTACHMENTS`].
    pub fn attach_file(
        &mut self,
        plugin: &str,
        to: &str,
        path: &Path,
    ) -> Result<ChatAttachment, AppError> {
        self.session.ai.attach_file(plugin, to, path)
    }

    /// Attach `bytes`, such as a pasted screenshot, as a file called
    /// `name`, made safe for every system. Fails as [`Self::attach_file`].
    pub fn attach_bytes(
        &mut self,
        plugin: &str,
        to: &str,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<ChatAttachment, AppError> {
        self.session.ai.attach_bytes(plugin, to, name, bytes)
    }

    /// The files attached to the message you're writing to `to`, in the
    /// order you added them.
    pub fn attachments(&self, plugin: &str, to: &str) -> Vec<ChatAttachment> {
        self.session.ai.attached(plugin, to).unwrap_or_default()
    }

    /// Take the attachment `id` off the message you're writing. Nothing is
    /// deleted: no copy exists yet.
    pub fn remove_attachment(&mut self, plugin: &str, id: &str) {
        self.session.ai.remove_attachment(plugin, id);
    }

    /// Goes up each time a file is attached, removed or sent. Drawing asks
    /// for [`Self::attachments`] again only then.
    pub fn attachments_version(&self) -> u64 {
        self.session.ai.attachments_version()
    }

    /// The name the unsent words for `to`, a chat or an Orb as
    /// [`Self::composer_attaches_to`] names it, are kept under. It changes
    /// once a new chat has its files.
    pub fn unsent_key(&self, to: &str) -> String {
        self.session.ai.unsent_key(to)
    }

    /// The words you wrote and haven't sent, kept under `key` on this
    /// device: every window shows the same.
    pub fn unsent_words(&self, key: &str) -> Option<String> {
        self.session.ai.unsent_words(key)
    }

    /// Goes up each time [`Self::unsent_words`] changes.
    pub fn unsent_version(&self) -> u64 {
        self.session.ai.unsent_version()
    }

    /// Keep `words` under `key` until you send them, through a restart too.
    /// Blank words forget what's there.
    pub fn keep_unsent_words(&mut self, key: &str, words: &str) {
        self.session.ai.keep_unsent_words(key, words);
    }

    /// Read the encoded bytes of the unsent attachment `id` on another
    /// thread, which hands them to `done`: none when it isn't an image of
    /// at most [`crate::MAX_IMAGE_BYTES`].
    pub fn read_attachment_picture(
        &self,
        plugin: &str,
        id: &str,
        done: impl FnOnce(Option<Arc<[u8]>>) + Send + 'static,
    ) {
        let ai = self.session.ai.clone();
        let (plugin, id) = (plugin.to_owned(), id.to_owned());
        std::thread::spawn(move || done(ai.attachment_picture(&plugin, &id)));
    }

    /// Find the files that `@` followed by `typed` offers in a message to
    /// `to`, a chat or an Orb as [`Self::composer_attaches_to`] names it,
    /// on another thread, which hands them to `found`: best first, at most
    /// [`crate::CHAT_MENTION_LIMIT`], and with nothing typed the ones that
    /// changed last. A file the Orb's `reads` leave out isn't among them.
    /// Put [`ChatMention::link`] in the message in place of `@` and what
    /// follows it.
    ///
    /// Aliases come from a longer read: until the first ends they're
    /// missing, and `read` runs when it ends.
    pub fn find_chat_mentions(
        &self,
        to: &str,
        typed: &str,
        read: impl FnOnce() + Send + 'static,
        found: impl FnOnce(Vec<ChatMention>) + Send + 'static,
    ) {
        let Some(links) = self.message_links() else {
            found(Vec::new());
            return;
        };
        let recent: Vec<String> = if typed.trim().is_empty() {
            let gallery = self.gallery.iter();
            gallery.map(|file| file.relative_path.clone()).collect()
        } else {
            Vec::new()
        };
        let ai = self.session.ai.clone();
        let (to, typed) = (to.to_owned(), typed.to_owned());
        std::thread::spawn(move || {
            #[cfg(feature = "test-hooks")]
            let gate = ai.mention_gate();
            #[cfg(feature = "test-hooks")]
            if let Some(gate) = &gate {
                gate(&typed);
            }
            let readable = ai.readable(&to);
            let files = if typed.trim().is_empty() {
                let recent = recent.iter().map(String::as_str);
                links.mentions_of(recent.filter(|path| readable.allows(path)))
            } else {
                links.mentions(&typed, |path| readable.allows(path), read)
            };
            #[cfg(feature = "test-hooks")]
            if let Some(gate) = &gate {
                gate("found");
            }
            found(files);
        });
    }

    /// The files `text` names, a message of yours as its file holds it.
    /// Draw one that's `attached` as an image or a file chip, any other
    /// as its name in place of [`MessageFile::range`], and one without a
    /// path as gone. It reads no file, but parses `text`: keep the result
    /// while the text and [`Self::chat_files_version`] stay the same.
    pub fn message_files(&self, text: &str) -> Vec<MessageFile> {
        self.message_links()
            .map(|links| links.message_files(text))
            .unwrap_or_default()
    }

    /// Goes up each time the workspace's files are listed again, after
    /// which [`Self::message_files`] and [`Self::chat_file_preview`] may
    /// answer differently.
    pub fn chat_files_version(&self) -> u64 {
        self.message_links().map_or(0, |links| links.seq())
    }

    /// The small picture of `file`, made on another thread as the Files
    /// gallery's are: [`GalleryPreview::Pending`] until it's there, and
    /// [`GalleryPreview::None`] for a kind of file that has none.
    pub fn chat_file_preview(&self, file: &MessageFile) -> GalleryPreview {
        let Some((workspace, path)) = self.workspace.as_ref().zip(file.path.as_deref()) else {
            return GalleryPreview::None;
        };
        let Ok(found) = workspace.engine().validated_file_path(path, u64::MAX) else {
            return GalleryPreview::None;
        };
        let changed = std::fs::metadata(found)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|since| i64::try_from(since.as_nanos()).ok())
            .unwrap_or_default();
        self.gallery_preview(path, changed, file.kind)
    }

    /// What the plugin `plugin` reaches through the AI interface, so a
    /// test can call it as the plugin does.
    #[cfg(feature = "test-hooks")]
    pub fn ai_chats(&self, plugin: &str) -> Arc<dyn plugin_host::AiChats> {
        self.session.ai.access(plugin)
    }

    /// What links in a chat's message lead to.
    fn message_links(&self) -> Option<NoteLinks> {
        let workspace = self.workspace.as_ref()?;
        Some(NoteLinks::new(
            A_MESSAGE,
            self.session.link_files.clone(),
            workspace.shared_engine(),
            self.session.remote_images.clone(),
        ))
    }
}
