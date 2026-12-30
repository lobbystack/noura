//! Asynchronous thumbnail previews for the Files home gallery: images,
//! PDFs (page 1 via `hayro`), and Office/OpenDocument/Keynote/RTF files
//! (macOS QuickLook thumbnails, embedded archive thumbnails, or capped
//! text excerpts).

use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::{Cursor, Read},
    panic::AssertUnwindSafe,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};

use hayro::{
    PixmapSettings, RenderCache, RenderSettings,
    hayro_interpret::InterpreterSettings,
    hayro_syntax::Pdf,
    vello_cpu::color::{AlphaColor, Srgb},
};
use local_core::WorkspaceEngine;

use crate::{FileKind, MAX_IMAGE_BYTES};

/// Maximum number of cached previews across the gallery.
const MAX_CACHE_ENTRIES: usize = 96;
/// Maximum total payload bytes held in the preview cache.
const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;
/// Maximum PDF / Office file size read for a gallery thumbnail.
const MAX_DOC_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum uncompressed embedded archive thumbnail size (zip-bomb cap).
const MAX_ZIP_THUMB_BYTES: u64 = 2 * 1024 * 1024;
/// Maximum uncompressed XML/RTF bytes read for text fallback previews.
const MAX_ZIP_XML_BYTES: u64 = 512 * 1024;
/// Maximum extracted characters shown in a text fallback card.
const MAX_EXCERPT_CHARS: usize = 360;
/// Target width in pixels for rendered PDF and QuickLook thumbnails.
const THUMB_WIDTH: f32 = 440.0;
/// Maximum height in pixels for rendered PDF thumbnails.
const THUMB_MAX_HEIGHT: f32 = 600.0;
/// Number of background worker threads generating gallery previews.
const WORKERS: usize = 2;

const WHITE: AlphaColor<Srgb> = AlphaColor::from_rgb8(255, 255, 255);

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

fn next_generation() -> u64 {
    NEXT_GENERATION.fetch_add(1, Ordering::Relaxed)
}

/// Preview state returned to UI crates for one gallery card.
#[derive(Debug, Clone)]
pub enum GalleryPreview {
    /// Queued or currently rendering on a worker thread.
    Pending,
    /// Pre-rasterized RGBA8 pixels (PDF page 1 or macOS QuickLook).
    Picture {
        width: u32,
        height: u32,
        rgba: Arc<[u8]>,
        generation: u64,
    },
    /// Encoded image bytes (workspace image or embedded archive thumbnail).
    ImageBytes {
        bytes: Arc<[u8]>,
        extension: Option<String>,
        generation: u64,
    },
    /// Text fallback excerpt extracted from a document or slide.
    DocumentText {
        title: Option<String>,
        excerpt: String,
        kind: FileKind,
    },
    /// Unsupported, encrypted, corrupt, or oversized file.
    None,
}

impl GalleryPreview {
    fn byte_len(&self) -> usize {
        match self {
            Self::Picture { rgba, .. } => rgba.len(),
            Self::ImageBytes { bytes, .. } => bytes.len(),
            Self::DocumentText { title, excerpt, .. } => {
                title.as_deref().map_or(0, str::len) + excerpt.len()
            }
            Self::Pending | Self::None => 0,
        }
    }
}

type CacheKey = (String, i64);

struct Job {
    engine: Arc<WorkspaceEngine>,
    key: CacheKey,
    kind: FileKind,
}

struct State {
    cache: HashMap<CacheKey, GalleryPreview>,
    order: VecDeque<CacheKey>,
    cache_bytes: usize,
    queue: Vec<Job>,
    pending: HashSet<CacheKey>,
    workers_started: bool,
    stop: bool,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    generation: u64,
}

struct Inner {
    state: Mutex<State>,
    ready: Condvar,
}

/// Bounded asynchronous thumbnail generator shared by a session's windows.
pub(crate) struct GalleryPreviews {
    inner: Arc<Inner>,
    workers: Mutex<Vec<thread::JoinHandle<()>>>,
}

impl Default for GalleryPreviews {
    fn default() -> Self {
        Self::new()
    }
}

impl GalleryPreviews {
    pub(crate) fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                state: Mutex::new(State {
                    cache: HashMap::new(),
                    order: VecDeque::new(),
                    cache_bytes: 0,
                    queue: Vec::new(),
                    pending: HashSet::new(),
                    workers_started: false,
                    stop: false,
                    wake: None,
                    generation: 0,
                }),
                ready: Condvar::new(),
            }),
            workers: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn set_wake(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        let mut state = lock(&self.inner.state);
        state.wake = Some(wake);
    }

    /// Clear cached previews and pending queue when switching workspaces.
    pub(crate) fn clear(&self) {
        let mut state = lock(&self.inner.state);
        state.generation = state.generation.wrapping_add(1);
        state.cache.clear();
        state.order.clear();
        state.cache_bytes = 0;
        state.queue.clear();
        state.pending.clear();
    }

    /// Return the cached preview for `(relative_path, mtime_ns)`, or enqueue
    /// generation on a background worker and return [`GalleryPreview::Pending`].
    pub(crate) fn get_or_request(
        &self,
        engine: &Arc<WorkspaceEngine>,
        relative_path: &str,
        mtime_ns: i64,
        kind: FileKind,
    ) -> GalleryPreview {
        if !matches!(
            kind,
            FileKind::Image | FileKind::Pdf | FileKind::Document | FileKind::Presentation
        ) {
            return GalleryPreview::None;
        }
        let key = (relative_path.to_owned(), mtime_ns);
        let mut state = lock(&self.inner.state);
        if let Some(found) = state.cache.get(&key).cloned() {
            touch(&mut state.order, &key);
            return found;
        }
        if state.stop {
            return GalleryPreview::None;
        }
        if !state.workers_started {
            state.workers_started = true;
            let mut started = Vec::with_capacity(WORKERS);
            for index in 0..WORKERS {
                let inner = Arc::clone(&self.inner);
                if let Ok(worker) = thread::Builder::new()
                    .name(format!("gallery-preview-{index}"))
                    .spawn(move || worker_loop(inner))
                {
                    started.push(worker);
                }
            }
            lock(&self.workers).extend(started);
        }
        if state.pending.insert(key.clone()) {
            state.queue.push(Job {
                engine: Arc::clone(engine),
                key,
                kind,
            });
            self.inner.ready.notify_one();
        }
        GalleryPreview::Pending
    }

    /// Stop the worker threads and wait for them, so any in-flight job
    /// drops its workspace engine handle before this returns.
    pub(crate) fn finish(&self) {
        {
            let mut state = lock(&self.inner.state);
            state.stop = true;
            state.queue.clear();
            state.pending.clear();
            state.wake = None;
        }
        self.inner.ready.notify_all();
        let current = thread::current().id();
        let workers = std::mem::take(&mut *lock(&self.workers));
        for worker in workers {
            if worker.thread().id() != current {
                let _ = worker.join();
            }
        }
    }
}

impl Drop for GalleryPreviews {
    fn drop(&mut self) {
        self.finish();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn touch(order: &mut VecDeque<CacheKey>, key: &CacheKey) {
    if let Some(pos) = order.iter().position(|existing| existing == key) {
        order.remove(pos);
    }
    order.push_back(key.clone());
}

fn insert_cache(state: &mut State, key: CacheKey, preview: GalleryPreview) {
    let added = preview.byte_len();
    if let Some(old) = state.cache.remove(&key) {
        state.cache_bytes = state.cache_bytes.saturating_sub(old.byte_len());
        state.order.retain(|existing| existing != &key);
    }
    state.cache_bytes = state.cache_bytes.saturating_add(added);
    state.cache.insert(key.clone(), preview);
    state.order.push_back(key);
    while state.cache.len() > MAX_CACHE_ENTRIES || state.cache_bytes > MAX_CACHE_BYTES {
        let Some(oldest) = state.order.pop_front() else {
            break;
        };
        if let Some(removed) = state.cache.remove(&oldest) {
            state.cache_bytes = state.cache_bytes.saturating_sub(removed.byte_len());
        }
    }
}

fn worker_loop(inner: Arc<Inner>) {
    loop {
        let (job, generation) = {
            let mut state = lock(&inner.state);
            while state.queue.is_empty() && !state.stop {
                state = inner
                    .ready
                    .wait(state)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            if state.stop {
                return;
            }
            // LIFO so cards currently in view render before scrolled-past cards.
            let job = state.queue.pop().unwrap();
            (job, state.generation)
        };
        let Job { engine, key, kind } = job;
        let preview = generate_preview(&engine, &key.0, kind);
        drop(engine);
        let wake = {
            let mut state = lock(&inner.state);
            if state.stop || state.generation != generation {
                continue;
            }
            state.pending.remove(&key);
            insert_cache(&mut state, key, preview);
            state.wake.clone()
        };
        if let Some(wake) = wake {
            wake();
        }
    }
}

/// Generate a thumbnail preview synchronously for `relative_path`.
pub fn generate_preview(
    engine: &WorkspaceEngine,
    relative_path: &str,
    kind: FileKind,
) -> GalleryPreview {
    let extension = extension_of(relative_path);
    match kind {
        FileKind::Image => {
            let Ok(bytes) = engine.read_file_bytes(relative_path, MAX_IMAGE_BYTES as u64) else {
                return GalleryPreview::None;
            };
            if bytes.is_empty() {
                return GalleryPreview::None;
            }
            GalleryPreview::ImageBytes {
                bytes: Arc::from(bytes),
                extension,
                generation: next_generation(),
            }
        }
        FileKind::Pdf => {
            let Ok(bytes) = engine.read_file_bytes(relative_path, MAX_DOC_FILE_BYTES) else {
                return GalleryPreview::None;
            };
            pdf_preview(&bytes)
        }
        FileKind::Document | FileKind::Presentation => {
            let Ok(disk_path) = engine.validated_file_path(relative_path, MAX_DOC_FILE_BYTES)
            else {
                return GalleryPreview::None;
            };
            #[cfg(target_os = "macos")]
            if let Some((width, height, rgba)) = macos_ql::thumbnail(&disk_path, 440, 330) {
                return GalleryPreview::Picture {
                    width,
                    height,
                    rgba,
                    generation: next_generation(),
                };
            }
            let Ok(bytes) = std::fs::read(&disk_path) else {
                return GalleryPreview::None;
            };
            office_preview(&bytes, extension.as_deref(), kind)
        }
        FileKind::Markdown | FileKind::Spreadsheet | FileKind::Other => GalleryPreview::None,
    }
}

fn extension_of(path: &str) -> Option<String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then(|| ext.to_ascii_lowercase())
}

/// Render page 1 of a PDF into an RGBA8 thumbnail, returning `None` if
/// encrypted, corrupt, or rendering panics.
pub fn pdf_preview(bytes: &[u8]) -> GalleryPreview {
    if bytes.is_empty() || bytes.len() as u64 > MAX_DOC_FILE_BYTES {
        return GalleryPreview::None;
    }
    let rendered = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let pdf = Pdf::new(bytes.to_vec()).ok()?;
        let pages = pdf.pages();
        let page = pages.first()?;
        let (width, height) = page.render_dimensions();
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return None;
        }
        let scale = (THUMB_WIDTH / width)
            .min(THUMB_MAX_HEIGHT / height)
            .max(0.05);
        let cache = RenderCache::new();
        let drawn = hayro::render(
            page,
            &cache,
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let out_w = u32::from(drawn.width());
        let out_h = u32::from(drawn.height());
        let expected = usize::from(drawn.width()) * usize::from(drawn.height()) * 4;
        if expected == 0 || drawn.data_as_u8_slice().len() != expected {
            return None;
        }
        Some((out_w, out_h, Arc::<[u8]>::from(drawn.data_as_u8_slice())))
    }));
    match rendered.ok().flatten() {
        Some((width, height, rgba)) => GalleryPreview::Picture {
            width,
            height,
            rgba,
            generation: next_generation(),
        },
        None => GalleryPreview::None,
    }
}

/// Extract an embedded thumbnail or a capped text excerpt from an Office,
/// OpenDocument, Keynote, or RTF file.
pub fn office_preview(bytes: &[u8], extension: Option<&str>, kind: FileKind) -> GalleryPreview {
    if bytes.is_empty() || bytes.len() as u64 > MAX_DOC_FILE_BYTES {
        return GalleryPreview::None;
    }
    if extension == Some("rtf") {
        let cap = (bytes.len() as u64).min(MAX_ZIP_XML_BYTES) as usize;
        let text = strip_rtf(&bytes[..cap]);
        if text.is_empty() {
            return GalleryPreview::None;
        }
        return GalleryPreview::DocumentText {
            title: None,
            excerpt: truncate_chars(&text, MAX_EXCERPT_CHARS),
            kind,
        };
    }
    let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) else {
        return GalleryPreview::None;
    };
    const THUMB_CANDIDATES: &[(&str, &str)] = &[
        ("docprops/thumbnail.jpeg", "jpeg"),
        ("docprops/thumbnail.jpg", "jpg"),
        ("docprops/thumbnail.png", "png"),
        ("thumbnails/thumbnail.png", "png"),
        ("quicklook/thumbnail.jpg", "jpg"),
        ("preview.jpg", "jpg"),
    ];
    let mut found_thumb: Option<(usize, &'static str)> = None;
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i)
            && let Ok(name) = entry.name()
        {
            let name = name.to_ascii_lowercase();
            if let Some((_, ext)) = THUMB_CANDIDATES
                .iter()
                .find(|(candidate, _)| *candidate == name)
            {
                found_thumb = Some((i, ext));
                break;
            }
        }
    }
    if let Some((index, ext)) = found_thumb
        && let Ok(entry) = archive.by_index(index)
        && let Some(data) = read_capped(entry, MAX_ZIP_THUMB_BYTES)
        && !data.is_empty()
    {
        return GalleryPreview::ImageBytes {
            bytes: Arc::from(data),
            extension: Some(ext.to_owned()),
            generation: next_generation(),
        };
    }

    let xml_target = match extension {
        Some("docx") => "word/document.xml",
        Some("pptx") => "ppt/slides/slide1.xml",
        Some("odt" | "odp") => "content.xml",
        _ => return GalleryPreview::None,
    };
    let mut xml_index = None;
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i)
            && entry
                .name()
                .is_ok_and(|name| name.eq_ignore_ascii_case(xml_target))
        {
            xml_index = Some(i);
            break;
        }
    }
    let Some(xml_index) = xml_index else {
        return GalleryPreview::None;
    };
    let Ok(entry) = archive.by_index(xml_index) else {
        return GalleryPreview::None;
    };
    let Some(data) = read_capped(entry, MAX_ZIP_XML_BYTES) else {
        return GalleryPreview::None;
    };
    let xml = String::from_utf8_lossy(&data);
    let extracted = extract_xml_text(&xml);
    if extracted.is_empty() {
        return GalleryPreview::None;
    }
    GalleryPreview::DocumentText {
        title: None,
        excerpt: truncate_chars(&extracted, MAX_EXCERPT_CHARS),
        kind,
    }
}

/// Read up to `limit` bytes from a ZIP entry; return `None` if the entry
/// expands past `limit` so zip bombs cannot consume memory.
fn read_capped(entry: impl Read, limit: u64) -> Option<Vec<u8>> {
    let mut buf = Vec::new();
    let read = entry
        .take(limit.saturating_add(1))
        .read_to_end(&mut buf)
        .ok()?;
    if read as u64 > limit {
        return None;
    }
    Some(buf)
}

fn extract_xml_text(xml: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    let mut in_text_node = false;
    let mut chars = xml.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            in_tag = true;
            tag.clear();
            continue;
        }
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let trimmed = tag.trim();
                let name = trimmed.split_whitespace().next().unwrap_or("");
                match name {
                    "w:t" | "a:t" | "text:p" | "text:h" | "text:span" => in_text_node = true,
                    "/w:t" | "/a:t" | "/text:span" => in_text_node = false,
                    "/w:p" | "/a:p" | "/text:p" | "/text:h" => {
                        in_text_node = false;
                        if !out.ends_with('\n') && !out.is_empty() {
                            out.push('\n');
                        }
                    }
                    _ => {}
                }
            } else if tag.len() < 64 {
                tag.push(ch);
            }
            continue;
        }
        if !in_text_node {
            continue;
        }
        if ch == '&' {
            let mut entity = String::new();
            while let Some(&next) = chars.peek() {
                chars.next();
                if next == ';' || entity.len() >= 10 {
                    break;
                }
                entity.push(next);
            }
            match entity.as_str() {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                code if code.starts_with('#') => {
                    let parsed = if let Some(hex) =
                        code.strip_prefix("#x").or_else(|| code.strip_prefix("#X"))
                    {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        code[1..].parse::<u32>().ok()
                    };
                    if let Some(decoded) = parsed.and_then(char::from_u32) {
                        out.push(decoded);
                    }
                }
                _ => {}
            }
        } else {
            out.push(ch);
        }
        if out.chars().count() >= MAX_EXCERPT_CHARS * 2 {
            break;
        }
    }
    clean_lines(&out)
}

fn strip_rtf(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::new();
    let mut depth: i32 = 0;
    let mut skip_depth: Option<i32> = None;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '{' => depth += 1,
            '}' => {
                if skip_depth == Some(depth) {
                    skip_depth = None;
                }
                depth = (depth - 1).max(0);
            }
            '\\' => {
                let Some(&next) = chars.peek() else {
                    break;
                };
                if matches!(next, '\\' | '{' | '}') {
                    chars.next();
                    if skip_depth.is_none() {
                        out.push(next);
                    }
                } else if next == '\'' {
                    chars.next();
                    let h1 = chars.next();
                    let h2 = chars.next();
                    if skip_depth.is_none()
                        && let (Some(h1), Some(h2)) = (h1, h2)
                        && let Ok(byte) = u8::from_str_radix(&format!("{h1}{h2}"), 16)
                        && byte >= 0x20
                    {
                        out.push(byte as char);
                    }
                } else if next == '*' {
                    chars.next();
                    skip_depth.get_or_insert(depth);
                } else if next.is_ascii_alphabetic() {
                    let mut word = String::new();
                    while let Some(&c) = chars.peek() {
                        if c.is_ascii_alphabetic() {
                            word.push(c);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    // Consume optional signed numeric parameter.
                    if matches!(chars.peek(), Some('-')) {
                        chars.next();
                    }
                    while matches!(chars.peek(), Some(c) if c.is_ascii_digit()) {
                        chars.next();
                    }
                    if matches!(chars.peek(), Some(' ')) {
                        chars.next();
                    }
                    if skip_depth.is_none() {
                        match word.as_str() {
                            "par" | "line" => out.push('\n'),
                            "tab" => out.push(' '),
                            "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header"
                            | "footer" | "xmlnstbl" => {
                                skip_depth.get_or_insert(depth);
                            }
                            _ => {}
                        }
                    }
                } else {
                    chars.next();
                }
            }
            '\r' | '\n' => {}
            other => {
                if skip_depth.is_none() {
                    out.push(other);
                }
            }
        }
        if out.chars().count() >= MAX_EXCERPT_CHARS * 2 {
            break;
        }
    }
    clean_lines(&out)
}

fn clean_lines(raw: &str) -> String {
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn truncate_chars(text: &str, max: usize) -> String {
    let mut chars = text.chars();
    let kept: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        format!("{}…", kept.trim_end())
    } else {
        kept
    }
}

#[cfg(target_os = "macos")]
mod macos_ql {
    use std::{
        ffi::c_void,
        path::Path,
        sync::{Arc, mpsc},
        time::Duration,
    };

    use block2::RcBlock;
    use objc2::{
        class, msg_send,
        rc::Retained,
        runtime::{AnyObject, Bool},
    };
    use objc2_foundation::{NSError, NSString, NSURL};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGSize {
        width: f64,
        height: f64,
    }

    // SAFETY: `CGSize` matches Apple's CoreGraphics `{CGSize=dd}` layout on 64-bit macOS.
    unsafe impl objc2::Encode for CGSize {
        const ENCODING: objc2::Encoding =
            objc2::Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }

    #[link(name = "QuickLookThumbnailing", kind = "framework")]
    unsafe extern "C" {}

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGImageGetWidth(image: *const c_void) -> usize;
        fn CGImageGetHeight(image: *const c_void) -> usize;
        fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
        fn CGColorSpaceRelease(space: *mut c_void);
        fn CGBitmapContextCreate(
            data: *mut c_void,
            width: usize,
            height: usize,
            bits_per_component: usize,
            bytes_per_row: usize,
            space: *mut c_void,
            bitmap_info: u32,
        ) -> *mut c_void;
        fn CGContextDrawImage(context: *mut c_void, rect: CGRect, image: *const c_void);
        fn CGContextRelease(context: *mut c_void);
    }

    /// `kCGImageAlphaPremultipliedLast` (1) | `kCGBitmapByteOrder32Big` (4 << 12).
    const RGBA_PREMULTIPLIED_32_BIG: u32 = 1 | (4 << 12);
    /// `QLThumbnailGenerationRequestRepresentationTypeThumbnail` only (no generic icons).
    const REPRESENTATION_THUMBNAIL_ONLY: usize = 1 << 2;

    /// Ask macOS QuickLook for a real thumbnail representation of `path`.
    pub(super) fn thumbnail(path: &Path, max_w: u32, max_h: u32) -> Option<(u32, u32, Arc<[u8]>)> {
        let path_str = path.to_str()?;
        let ns_path = NSString::from_str(path_str);
        let url: Retained<NSURL> = NSURL::fileURLWithPath(&ns_path);
        let req_cls = class!(QLThumbnailGenerationRequest);
        let size = CGSize {
            width: f64::from(max_w),
            height: f64::from(max_h),
        };
        // SAFETY: `QLThumbnailGenerationRequest` accepts a valid file NSURL,
        // point size, Retina scale, and representation bitmask.
        let request: Option<Retained<AnyObject>> = unsafe {
            let alloc = msg_send![req_cls, alloc];
            msg_send![
                alloc,
                initWithFileAtURL: &*url,
                size: size,
                scale: 2.0f64,
                representationTypes: REPRESENTATION_THUMBNAIL_ONLY,
            ]
        };
        let request = request?;
        // Ensure QuickLook never falls back to a generic file icon.
        unsafe {
            let _: () = msg_send![&*request, setIconMode: Bool::NO];
        }

        let (tx, rx) = mpsc::channel::<Option<(u32, u32, Arc<[u8]>)>>();
        let tx = std::sync::Mutex::new(Some(tx));
        let block = RcBlock::new(move |rep: *mut AnyObject, error: *mut NSError| {
            let result = if !rep.is_null() && error.is_null() {
                unsafe {
                    let cg_image: *const c_void = msg_send![rep, CGImage];
                    cg_image_to_rgba(cg_image, max_w, max_h)
                }
            } else {
                None
            };
            if let Ok(mut slot) = tx.lock()
                && let Some(sender) = slot.take()
            {
                let _ = sender.send(result);
            }
        });
        unsafe {
            let generator: *mut AnyObject =
                msg_send![class!(QLThumbnailGenerator), sharedGenerator];
            if generator.is_null() {
                return None;
            }
            let _: () = msg_send![
                generator,
                generateBestRepresentationForRequest: &*request,
                completionHandler: &*block,
            ];
        }
        rx.recv_timeout(Duration::from_millis(2500)).ok().flatten()
    }

    unsafe fn cg_image_to_rgba(
        image: *const c_void,
        max_w: u32,
        max_h: u32,
    ) -> Option<(u32, u32, Arc<[u8]>)> {
        if image.is_null() {
            return None;
        }
        let src_w = unsafe { CGImageGetWidth(image) };
        let src_h = unsafe { CGImageGetHeight(image) };
        if src_w == 0 || src_h == 0 {
            return None;
        }
        let scale = ((max_w as f64 * 2.0) / src_w as f64)
            .min((max_h as f64 * 2.0) / src_h as f64)
            .min(1.0);
        let width = ((src_w as f64 * scale).round() as usize).max(1);
        let height = ((src_h as f64 * scale).round() as usize).max(1);
        let bytes_per_row = width.checked_mul(4)?;
        let len = bytes_per_row.checked_mul(height)?;
        if len > 16 * 1024 * 1024 {
            return None;
        }
        let mut pixels = vec![0u8; len];
        let space = unsafe { CGColorSpaceCreateDeviceRGB() };
        if space.is_null() {
            return None;
        }
        let ctx = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast::<c_void>(),
                width,
                height,
                8,
                bytes_per_row,
                space,
                RGBA_PREMULTIPLIED_32_BIG,
            )
        };
        unsafe { CGColorSpaceRelease(space) };
        if ctx.is_null() {
            return None;
        }
        let rect = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: width as f64,
                height: height as f64,
            },
        };
        unsafe {
            CGContextDrawImage(ctx, rect, image);
            CGContextRelease(ctx);
        }
        Some((width as u32, height as u32, Arc::from(pixels)))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn zip_with(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut writer = zip::ZipWriter::new(Cursor::new(&mut buf));
            let options = zip::write::SimpleFileOptions::default();
            for (name, bytes) in entries {
                writer.start_file(*name, options).unwrap();
                writer.write_all(bytes).unwrap();
            }
            writer.finish().unwrap();
        }
        buf
    }

    fn minimal_pdf() -> Vec<u8> {
        b"%PDF-1.4\n\
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >> endobj\n\
4 0 obj << /Length 31 >> stream\n0.2 0.4 0.8 rg 20 20 160 160 re f\nendstream endobj\n\
xref\n0 5\n0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \n0000000115 00000 n \n0000000199 00000 n \n\
trailer << /Size 5 /Root 1 0 R >>\nstartxref\n281\n%%EOF\n"
            .to_vec()
    }

    #[test]
    fn pdf_preview_renders_page_one_and_rejects_corrupt_bytes() {
        match pdf_preview(&minimal_pdf()) {
            GalleryPreview::Picture {
                width,
                height,
                rgba,
                ..
            } => {
                assert!(width > 0 && height > 0);
                assert_eq!(rgba.len(), width as usize * height as usize * 4);
            }
            other => panic!("expected Picture, got {other:?}"),
        }
        assert!(matches!(pdf_preview(b"not a pdf"), GalleryPreview::None));
    }

    #[test]
    fn office_preview_prefers_embedded_thumbnail_and_falls_back_to_text() {
        let thumb = b"\x89PNG\r\n\x1a\nfake";
        let with_thumb = zip_with(&[
            ("docProps/thumbnail.png", thumb),
            (
                "word/document.xml",
                b"<w:document><w:p><w:t>Hello</w:t></w:p></w:document>",
            ),
        ]);
        match office_preview(&with_thumb, Some("docx"), FileKind::Document) {
            GalleryPreview::ImageBytes {
                bytes, extension, ..
            } => {
                assert_eq!(&*bytes, thumb);
                assert_eq!(extension.as_deref(), Some("png"));
            }
            other => panic!("expected ImageBytes, got {other:?}"),
        }

        let docx = zip_with(&[(
            "word/document.xml",
            b"<w:document><w:p><w:t>Quarterly &amp; Annual Report</w:t></w:p></w:document>",
        )]);
        match office_preview(&docx, Some("docx"), FileKind::Document) {
            GalleryPreview::DocumentText { excerpt, kind, .. } => {
                assert_eq!(kind, FileKind::Document);
                assert_eq!(excerpt, "Quarterly & Annual Report");
            }
            other => panic!("expected DocumentText, got {other:?}"),
        }

        let pptx = zip_with(&[(
            "ppt/slides/slide1.xml",
            b"<p:sld><a:p><a:t>Pitch Deck</a:t></a:p></p:sld>",
        )]);
        match office_preview(&pptx, Some("pptx"), FileKind::Presentation) {
            GalleryPreview::DocumentText { excerpt, kind, .. } => {
                assert_eq!(kind, FileKind::Presentation);
                assert_eq!(excerpt, "Pitch Deck");
            }
            other => panic!("expected DocumentText, got {other:?}"),
        }
    }

    #[test]
    fn office_preview_caps_zip_bomb_entries_and_parses_rtf() {
        let oversized = vec![b'x'; MAX_ZIP_THUMB_BYTES as usize + 64];
        let bomb = zip_with(&[("docProps/thumbnail.png", &oversized)]);
        assert!(matches!(
            office_preview(&bomb, Some("docx"), FileKind::Document),
            GalleryPreview::None
        ));

        let rtf = br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}Hello world\par Second line}";
        match office_preview(rtf, Some("rtf"), FileKind::Document) {
            GalleryPreview::DocumentText { excerpt, .. } => {
                assert_eq!(excerpt, "Hello world\nSecond line");
            }
            other => panic!("expected DocumentText, got {other:?}"),
        }
    }

    #[test]
    fn image_preview_reads_workspace_file_and_rejects_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine = WorkspaceEngine::create_with_app_data(dir.path(), app_data.path()).unwrap();
        let png = b"\x89PNG\r\n\x1a\nhello";
        std::fs::write(dir.path().join("photo.png"), png).unwrap();

        match generate_preview(&engine, "photo.png", FileKind::Image) {
            GalleryPreview::ImageBytes {
                bytes, extension, ..
            } => {
                assert_eq!(&*bytes, png);
                assert_eq!(extension.as_deref(), Some("png"));
            }
            other => panic!("expected ImageBytes, got {other:?}"),
        }
        assert!(matches!(
            generate_preview(&engine, "../photo.png", FileKind::Image),
            GalleryPreview::None
        ));
    }
}
