//! The small pictures of files in chats: the ones attached to the message
//! you write, and the ones in messages you sent. Another thread reads,
//! decodes and shrinks each, so drawing one only looks it up. Every window
//! shares them, and ones no chat draws any more go.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use app_core::{App, GalleryPreview, MessageFile};
use egui::{ColorImage, Context, Id, TextureHandle, TextureOptions};

use crate::image_decoders::thumbnail;

/// How many pictures stay while nothing draws them.
const KEPT: usize = 60;

/// How many passes a picture that nothing draws stays at least.
const PASSES: u64 = 120;

/// Where a picture stands.
#[derive(Clone)]
pub(super) enum Picture {
    Loading,
    Ready(TextureHandle),
    /// It isn't an image Noura can draw.
    Failed,
}

type Decoded = Arc<Mutex<Option<Option<ColorImage>>>>;

struct Entry {
    shown: Picture,
    /// Where the thread that decodes it puts it.
    decoding: Option<Decoded>,
    /// The version of the workspace's files it was last checked against.
    checked: Option<u64>,
    /// The generation of the bytes it was made from.
    generation: u64,
    /// The pass that last drew it.
    used: u64,
}

impl Entry {
    fn new() -> Self {
        Self {
            shown: Picture::Loading,
            decoding: None,
            checked: None,
            generation: 0,
            used: 0,
        }
    }
}

#[derive(Clone, Default)]
struct Pictures(Arc<Mutex<HashMap<String, Entry>>>);

/// The picture of the unsent attachment `id` of `plugin`, at most `side`
/// pixels on its longer side.
pub(super) fn attached(ctx: &Context, app: &App, plugin: &str, id: &str, side: u32) -> Picture {
    let key = format!("{plugin} {id}");
    entry(ctx, &key, |entry| {
        if entry.checked.is_none() {
            entry.checked = Some(0);
            let (decoded, ctx) = (Decoded::default(), ctx.clone());
            entry.decoding = Some(decoded.clone());
            app.read_attachment_picture(plugin, id, move |bytes| {
                finish(&ctx, &decoded, bytes.as_deref(), side);
            });
        }
    })
}

/// The picture of `file` in a message you sent, at most `side` pixels on
/// its longer side. It's read again once the file changes, and the old one
/// shows meanwhile.
pub(super) fn sent(ctx: &Context, app: &App, file: &MessageFile, side: u32) -> Picture {
    let Some(path) = &file.path else {
        return Picture::Failed;
    };
    let version = app.chat_files_version();
    entry(ctx, &format!("/{path}"), |entry| {
        if entry.checked == Some(version) {
            return;
        }
        match app.chat_file_preview(file) {
            GalleryPreview::Pending => {}
            GalleryPreview::ImageBytes {
                bytes, generation, ..
            } => {
                entry.checked = Some(version);
                if entry.generation != generation {
                    entry.generation = generation;
                    let (decoded, ctx) = (Decoded::default(), ctx.clone());
                    entry.decoding = Some(decoded.clone());
                    std::thread::spawn(move || finish(&ctx, &decoded, Some(&bytes), side));
                }
            }
            _ => {
                entry.checked = Some(version);
                entry.shown = Picture::Failed;
            }
        }
    })
}

/// On a thread of its own: decode `bytes` and hand them to the entry that
/// waits on `decoded`.
fn finish(ctx: &Context, decoded: &Decoded, bytes: Option<&[u8]>, side: u32) {
    // A malformed image must not leave its picture loading forever.
    let image = std::panic::catch_unwind(|| bytes.and_then(|bytes| thumbnail(bytes, side)));
    *decoded.lock().unwrap_or_else(PoisonError::into_inner) = Some(image.ok().flatten());
    ctx.request_repaint();
}

fn entry(ctx: &Context, key: &str, ask: impl FnOnce(&mut Entry)) -> Picture {
    let pictures: Pictures = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Pictures>(Id::unique("chat-pictures"))
            .clone()
    });
    let pass = ctx.cumulative_pass_nr();
    let mut pictures = pictures.0.lock().unwrap_or_else(PoisonError::into_inner);
    if pictures.len() > KEPT && !pictures.contains_key(key) {
        pictures.retain(|_, entry| entry.used + PASSES > pass);
    }
    let entry = pictures.entry(key.to_owned()).or_insert_with(Entry::new);
    entry.used = pass;
    ask(entry);
    let decoded = entry.decoding.as_ref().and_then(|decoded| {
        decoded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    });
    if let Some(decoded) = decoded {
        entry.decoding = None;
        entry.shown = decoded.map_or(Picture::Failed, |image| {
            Picture::Ready(ctx.load_texture(
                format!("noura-chat-picture-{key}"),
                image,
                TextureOptions::LINEAR,
            ))
        });
    }
    entry.shown.clone()
}
