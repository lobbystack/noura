//! Remote images in notes load only when you ask, so opening a note never
//! tells a website you read it. Each address loads once through
//! `local-core`'s fetcher, and a failed load can be tried again. Every
//! window shares what loaded.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use local_core::{RemoteImage, RemoteImageFetcher};

/// Where a remote image stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteImageState {
    /// Nobody asked for it yet, so Noura sent no request.
    NotLoaded,
    Loading,
    /// Its bytes, as the server sent them.
    Loaded(Arc<RemoteImage>),
    /// Why the load failed, in plain words. Loading again tries again.
    Failed(String),
}

/// How many bytes of loaded images the cache keeps. Past this, the images
/// used least recently go, and a note shows them as not loaded again.
const CACHE_BYTES: usize = 160 * 1024 * 1024;

/// How many images load at once. The rest wait their turn.
const LOADERS: usize = 4;

/// What runs once a load ends.
type Done = Box<dyn FnOnce() + Send>;

/// The remote images of the open workspace's notes.
#[derive(Default)]
pub(crate) struct RemoteImages {
    fetcher: RwLock<RemoteImageFetcher>,
    cache: Mutex<Cache>,
    /// Counts the loads that ended.
    seq: AtomicU64,
}

/// Each image's state, and what the loaded ones hold.
struct Cache {
    states: HashMap<String, RemoteImageState>,
    /// When each loaded image was last shown, by address, as a tick of
    /// `clock`.
    used: HashMap<String, u64>,
    clock: u64,
    /// The bytes the loaded images hold.
    bytes: usize,
    /// The addresses waiting for a loader, each with what runs once its
    /// load ends.
    waiting: VecDeque<(String, Done)>,
    /// How many loaders run.
    loaders: usize,
    /// The most bytes the loaded images may hold.
    limit: usize,
}

impl Default for Cache {
    fn default() -> Self {
        Self {
            states: HashMap::new(),
            used: HashMap::new(),
            clock: 0,
            bytes: 0,
            waiting: VecDeque::new(),
            loaders: 0,
            limit: CACHE_BYTES,
        }
    }
}

impl Cache {
    /// Keep `state` for `url`, then let the images used least recently go
    /// until the loaded ones fit the limit.
    fn set(&mut self, url: String, state: RemoteImageState) {
        if let RemoteImageState::Loaded(image) = &state {
            self.bytes += image.bytes.len();
            self.clock += 1;
            self.used.insert(url.clone(), self.clock);
        }
        if let Some(RemoteImageState::Loaded(old)) = self.states.insert(url.clone(), state) {
            self.bytes -= old.bytes.len();
        }
        if !matches!(self.states.get(&url), Some(RemoteImageState::Loaded(_))) {
            self.used.remove(&url);
        }
        while self.bytes > self.limit {
            let Some(oldest) = self
                .used
                .iter()
                .min_by_key(|(_, tick)| **tick)
                .map(|(url, _)| url.clone())
            else {
                break;
            };
            self.used.remove(&oldest);
            if let Some(RemoteImageState::Loaded(image)) = self.states.remove(&oldest) {
                self.bytes -= image.bytes.len();
            }
        }
    }
}

impl RemoteImages {
    pub(crate) fn state(&self, url: &str) -> RemoteImageState {
        let mut cache = self.lock();
        let state = cache
            .states
            .get(url)
            .cloned()
            .unwrap_or(RemoteImageState::NotLoaded);
        if matches!(state, RemoteImageState::Loaded(_)) {
            cache.clock += 1;
            let tick = cache.clock;
            cache.used.insert(url.to_owned(), tick);
        }
        state
    }

    pub(crate) fn seq(&self) -> u64 {
        self.seq.load(Ordering::SeqCst)
    }

    /// Start loading `url` unless it's loading or loaded, and call `done`
    /// once the load ends. At most [`LOADERS`] loads run at once.
    pub(crate) fn load(self: &Arc<Self>, url: &str, done: impl FnOnce() + Send + 'static) {
        let start = {
            let mut cache = self.lock();
            if matches!(
                cache.states.get(url),
                Some(RemoteImageState::Loading | RemoteImageState::Loaded(_))
            ) {
                return;
            }
            cache.set(url.to_owned(), RemoteImageState::Loading);
            cache.waiting.push_back((url.to_owned(), Box::new(done)));
            let start = cache.loaders < LOADERS;
            if start {
                cache.loaders += 1;
            }
            start
        };
        if !start {
            return;
        }
        let images = Arc::clone(self);
        let spawned = std::thread::Builder::new()
            .name("remote-images".into())
            .spawn(move || images.run_loader());
        if let Err(error) = spawned {
            tracing::warn!(%error, "could not start a remote image loader");
            self.lock().loaders -= 1;
        }
    }

    /// Load the waiting images one after another until none waits.
    fn run_loader(&self) {
        loop {
            let (url, done) = {
                let mut cache = self.lock();
                match cache.waiting.pop_front() {
                    Some(job) => job,
                    None => {
                        cache.loaders -= 1;
                        return;
                    }
                }
            };
            let fetcher = self
                .fetcher
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone();
            let state = match fetcher.fetch(&url) {
                Ok(image) => RemoteImageState::Loaded(Arc::new(image)),
                Err(error) => {
                    tracing::info!(code = %error.code, "a remote image didn't load");
                    RemoteImageState::Failed(failure(&error.code))
                }
            };
            self.lock().set(url, state);
            self.seq.fetch_add(1, Ordering::SeqCst);
            done();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Cache> {
        self.cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[cfg(feature = "test-hooks")]
    pub(crate) fn allow_loopback(&self) {
        *self
            .fetcher
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) =
            RemoteImageFetcher::allowing_loopback();
    }
}

/// Why a load failed, as a note shows it.
fn failure(code: &str) -> String {
    match code {
        "not_an_image" => "That address isn\u{2019}t an image.",
        "image_too_large" => "The image is larger than 20 MB.",
        "image_timeout" => "The image took too long to load.",
        "image_address_invalid" => "Noura loads images only from web addresses.",
        "image_address_private" => {
            "Noura doesn\u{2019}t load images from this computer or a private network."
        }
        _ => "Noura couldn\u{2019}t load the image.",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(len: usize) -> RemoteImageState {
        RemoteImageState::Loaded(Arc::new(RemoteImage {
            bytes: vec![0; len],
            content_type: "image/png".to_owned(),
        }))
    }

    #[test]
    fn the_images_used_least_recently_go_once_the_cache_is_full() {
        let images = RemoteImages::default();
        images.lock().limit = 10;
        images.lock().set("a".into(), image(4));
        images.lock().set("b".into(), image(4));
        // Showing a makes b the one used least recently.
        assert!(matches!(images.state("a"), RemoteImageState::Loaded(_)));
        images.lock().set("c".into(), image(4));

        assert!(matches!(images.state("a"), RemoteImageState::Loaded(_)));
        assert_eq!(images.state("b"), RemoteImageState::NotLoaded);
        assert!(matches!(images.state("c"), RemoteImageState::Loaded(_)));
        assert_eq!(images.lock().bytes, 8);

        // A load that starts again replaces what the image held.
        images.lock().set("a".into(), RemoteImageState::Loading);
        assert_eq!(images.lock().bytes, 4);
        assert_eq!(images.lock().used.len(), 1);
    }
}
