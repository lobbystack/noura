//! The files your message points at, as a request carries them. A message
//! is plain Markdown: `[[Garden]]` mentions a file and `![[photo.jpg]]`
//! attaches one. An attached image goes with the message for a model that
//! takes images. Any other file goes as its path alone, in a line after
//! the message, and the model opens it with `read`, which applies the
//! run's rules and leaves a record.
//!
//! A file counts only where `read` would open it: inside the workspace,
//! off symlinks, not ignored and inside the Orb's `reads`. A link that
//! leads nowhere, or to a file the run may not read, adds nothing.

use local_core::{
    AiContentPart, AiTransportMessage, ChatMessage, ChatMessageKind, WorkspaceEngine,
};
use workspace_format::{
    links::{body_links, link_path, link_title},
    orb::{self, StartedBy, UntrustedEntry},
};

use super::{Ai, history, images, lock, notes};

/// The most images one message sends. The rest go by their paths.
const MAX_IMAGES: usize = 20;

/// The most paths one message names.
const MAX_PATHS: usize = 50;

/// The files one message points at.
#[derive(Debug, Default)]
struct Pointed {
    /// The attached images, ready to send.
    images: Vec<images::Picture>,
    /// The attached images a model that takes none misses.
    unseen: Vec<String>,
    /// Every other file.
    paths: Vec<String>,
}

impl Pointed {
    /// The message that says `content` with these files.
    fn message(self, content: &str) -> AiTransportMessage {
        let mut said = content.to_owned();
        let mut line = |words: &str| {
            said.push_str("\n\n");
            said.push_str(words);
        };
        if !self.paths.is_empty() {
            line(&format!(
                "[Files the person mentioned in this message: {}]",
                self.paths.join(", ")
            ));
        }
        if !self.unseen.is_empty() {
            line(&format!(
                "[Images the person attached to this message: {}. This model doesn't take \
                 images.]",
                self.unseen.join(", ")
            ));
        }
        let mut message = history::text("user", &said);
        message.content.extend(
            self.images
                .into_iter()
                .map(|(media_type, data)| AiContentPart::Image { media_type, data }),
        );
        message
    }
}

impl Ai {
    /// Your message `message` among `messages`, as the requests of the run
    /// `run` carry it.
    pub(super) fn your_message(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        messages: &[ChatMessage],
        message: &ChatMessage,
        takes_images: bool,
    ) -> AiTransportMessage {
        let plain = || history::text("user", &message.content);
        let links = body_links(&message.content);
        if links.is_empty() || !self.is_yours(run, engine, messages, message) {
            return plain();
        }
        let Ok(reads) = self.run_reads(run, engine) else {
            return plain();
        };
        let mut pointed = Pointed::default();
        let mut seen: Vec<(String, bool)> = Vec::new();
        for link in links {
            let target = &message.content[link.target];
            let Ok(Some(path)) = engine.resolve_file(Some(&message.relative_path), target) else {
                continue;
            };
            let image = link.embed && notes::image_type(&path).is_some();
            let known = (path, image);
            if seen.contains(&known) {
                continue;
            }
            let path = known.0.clone();
            seen.push(known);
            // A name with a line break could end the line it stands in.
            if path.chars().any(char::is_control)
                || !notes::sees(engine, &path, &|path| reads.allow(engine, path))
                || !is_file(engine, &path)
            {
                continue;
            }
            if image && !takes_images {
                pointed.unseen.push(path);
            } else if image
                && pointed.images.len() < MAX_IMAGES
                && let Some(picture) = self.message_image(run, engine, &path)
            {
                pointed.images.push(picture);
            } else if pointed.paths.len() < MAX_PATHS {
                pointed.paths.push(path);
            }
        }
        pointed.message(&message.content)
    }

    /// Whether you wrote the user message `message`. The first message of
    /// a run a trigger started is Noura's, and holds the text of the note
    /// that set it off, whose links aren't yours.
    fn is_yours(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        messages: &[ChatMessage],
        message: &ChatMessage,
    ) -> bool {
        // Only an Orb's thread holds messages from triggers.
        if lock(&self.state)
            .runs
            .get(run)
            .is_some_and(|run| run.orb.is_none())
        {
            return true;
        }
        // One you sent while a run worked is yours, whatever started the run
        // that took it.
        if message.given().is_some() {
            return true;
        }
        let first = messages
            .iter()
            .find(|other| {
                other.kind == ChatMessageKind::User
                    && other.run_id == message.run_id
                    && other.given().is_none()
            })
            .is_none_or(|first| first.id == message.id);
        !first
            || engine
                .read_object(&message.run_id)
                .ok()
                .and_then(|object| orb::read_orb_run(&object).ok())
                .is_some_and(|record| record.started_by == StartedBy::You)
    }

    /// The image at `path` for the run `run`, read once and kept for the
    /// rest of the run, so its requests repeat the same bytes. One that
    /// another member last edited, or that a run downloaded, taints the run
    /// as reading it does.
    fn message_image(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        path: &str,
    ) -> Option<images::Picture> {
        if let Some(known) = lock(&self.state)
            .runs
            .get(run)
            .and_then(|run| run.pictures.get(path))
        {
            return known.clone();
        }
        let mut picture = images::load(engine, path)
            .inspect_err(|reason| tracing::warn!(?reason, "an attached image can't be sent"))
            .ok();
        if picture.is_some()
            && let Some(label) = self.read_label(path)
            && let Err(error) = self.take_untrusted(
                run,
                engine,
                UntrustedEntry {
                    step: 0,
                    label,
                    source: path.to_owned(),
                },
            )
        {
            // No tool result holds the label too, so without its entry
            // the run would count as untainted.
            tracing::warn!(code = %error.code, "an attached image stays out of its request");
            picture = None;
        }
        if let Some(run) = lock(&self.state).runs.get_mut(run) {
            run.pictures.insert(path.to_owned(), picture.clone());
        }
        picture
    }
}

/// Whether a file is at `path`, inside the workspace and off symlinks. One
/// only the cloud holds counts: `read` says it isn't downloaded.
fn is_file(engine: &WorkspaceEngine, path: &str) -> bool {
    match engine.validated_file_path(path, u64::MAX) {
        Ok(_) => true,
        Err(error) => error.code == "file_not_downloaded",
    }
}

/// `message` as a title reads it: each link as its label or its file's
/// name, embeds left out. When the message holds nothing else, the name of
/// the first embedded file.
pub(super) fn without_links(message: &str) -> String {
    let links = body_links(message);
    let name = |range: std::ops::Range<usize>| link_title(&link_path(&message[range])).to_owned();
    let mut said = String::with_capacity(message.len());
    let mut copied = 0;
    for link in &links {
        said.push_str(&message[copied..link.whole.start]);
        if !link.embed {
            match &link.label {
                Some(label) => said.push_str(&message[label.clone()]),
                None => said.push_str(&name(link.target.clone())),
            }
        }
        copied = link.whole.end;
    }
    said.push_str(&message[copied..]);
    // Links in code and unclosed ones keep their brackets above, and a
    // title shows none.
    let said = said.replace("![[", "").replace("[[", "").replace("]]", "");
    let holds_words = said.chars().any(char::is_alphanumeric);
    match links.iter().find(|link| link.embed) {
        Some(embed) if !holds_words => name(embed.target.clone()),
        Some(_) => said
            .lines()
            .filter(|line| line.chars().any(char::is_alphanumeric))
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join("\n"),
        None => said,
    }
}
