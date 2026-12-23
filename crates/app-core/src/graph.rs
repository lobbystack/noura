//! A plugin's graph on its way to the screen: `graph-layout` places its
//! dots on a thread of its own while the window keeps drawing. When the
//! picture changes, only the dots around the change move.
//!
//! The places are kept in the app data beside the workspace's index, so
//! the graph opens as you left it and at once. That file is a cache like
//! the index: it belongs to one device, holds hashes rather than paths,
//! and can go at any time.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

pub use graph_layout::{Drag, Graph, Neighbours, Point, arrange};
pub use plugin_host::{Dot, DotKind, Picture};

use crate::{App, OpenAs, files::is_markdown};

/// How long a burst of changes has to pause before the dots around them
/// move, and the longest they wait.
const PAUSE: Duration = Duration::from_millis(350);
const LONGEST_WAIT: Duration = Duration::from_secs(2);

/// How many dots may change before the whole picture is placed again
/// rather than mended: this many, or this part of them all.
const MENDED: usize = 24;
const MENDED_PART: usize = 3;

/// Wakes the window that shows the graph.
pub type Wake = Box<dyn Fn() + Send>;

/// A plugin's picture, with what placing and drawing it need.
#[derive(Debug, Default)]
pub struct GraphPicture {
    pub source: Arc<Picture>,
    pub graph: Graph,
    pub degrees: Vec<u32>,
    pub near: Neighbours,
}

/// A dot's radius for its number of links.
pub fn radius(links: u32) -> f32 {
    (3.1 + 1.8 * (links as f32).sqrt()).min(20.0)
}

impl GraphPicture {
    pub fn new(source: Arc<Picture>) -> Self {
        let mut seen = HashSet::with_capacity(source.lines.len());
        let mut graph = Graph {
            ids: source.dots.iter().map(|dot| stable_hash(&dot.id)).collect(),
            radii: Vec::new(),
            links: source
                .lines
                .iter()
                .map(|(from, to)| [*from.min(to), *from.max(to)])
                .filter(|[from, to]| from != to && seen.insert((*from, *to)))
                .collect(),
        };
        let degrees = graph.degrees();
        graph.radii = degrees.iter().map(|links| radius(*links)).collect();
        let near = Neighbours::new(graph.len(), &graph.links);
        Self {
            source,
            graph,
            degrees,
            near,
        }
    }

    /// The dots, as the plugin gave them.
    pub fn dots(&self) -> &[Dot] {
        &self.source.dots
    }

    /// Stands for what the dot `node` has lines to, whatever their order.
    fn surroundings(&self, node: u32) -> u64 {
        self.near.of(node).iter().fold(0, |sum: u64, other| {
            let id = self.graph.ids[*other as usize];
            sum.wrapping_add((id ^ (id >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9) | 1)
        })
    }
}

/// How far a picture has come.
#[derive(Clone, Default)]
pub struct Progress {
    /// Changes with each new picture or set of places.
    pub version: u64,
    pub picture: Arc<GraphPicture>,
    pub places: Arc<Vec<Point>>,
    /// These places come from placing the whole picture, not from mending
    /// the one before.
    pub whole: bool,
}

#[derive(Default)]
struct State {
    wanted: Option<Arc<Picture>>,
    /// Dots you pulled somewhere else since the last picture.
    pulled: Vec<(u64, Point)>,
    stopped: bool,
    now: Progress,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }
}

/// The thread that places one graph's dots. Dropping this stops it.
pub struct GraphWork {
    shared: Arc<Shared>,
    /// The picture asked for last.
    asked: Option<Arc<Picture>>,
}

impl GraphWork {
    /// Start placing the pictures [`Self::show`] gets, from the places
    /// `cache` holds, and call `wake` as they're placed.
    pub fn start(cache: Option<PathBuf>, wake: Wake) -> Self {
        let shared = Arc::<Shared>::default();
        let placer = Placer {
            shared: shared.clone(),
            known: Known::read(cache.as_deref()),
            cache,
            pulled: HashMap::new(),
            wake,
        };
        let started = std::thread::Builder::new()
            .name("graph".into())
            .spawn(move || placer.run());
        if let Err(error) = started {
            tracing::warn!(%error, "the graph's thread didn't start");
        }
        Self {
            shared,
            asked: None,
        }
    }

    /// Place `picture` next, unless it was asked for already.
    pub fn show(&mut self, picture: &Arc<Picture>) {
        if self
            .asked
            .as_ref()
            .is_some_and(|asked| Arc::ptr_eq(asked, picture))
        {
            return;
        }
        self.asked = Some(picture.clone());
        self.shared.lock().wanted = Some(picture.clone());
        self.shared.changed.notify_one();
    }

    /// Keep the dots you pulled where they are now while the page is
    /// open: each dot's hashed ID and place.
    pub fn keep(&self, pulled: impl IntoIterator<Item = (u64, Point)>) {
        self.shared.lock().pulled.extend(pulled);
    }

    pub fn now(&self) -> Progress {
        self.shared.lock().now.clone()
    }
}

impl Drop for GraphWork {
    fn drop(&mut self) {
        self.shared.lock().stopped = true;
        self.shared.changed.notify_one();
    }
}

/// Where a dot was, and what it had lines to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    at: Point,
    surroundings: u64,
}

/// The places of every dot shown so far, and how many changed since the
/// whole picture was placed.
#[derive(Default, Debug, PartialEq)]
struct Known {
    places: HashMap<u64, Place>,
    mended: u32,
}

struct Placer {
    shared: Arc<Shared>,
    cache: Option<PathBuf>,
    known: Known,
    pulled: HashMap<u64, Point>,
    wake: Wake,
}

impl Placer {
    fn run(mut self) {
        let mut first = true;
        while let Some(source) = self.next() {
            // A plugin draws again after every change to the files, most of
            // which leave the picture as it was.
            if !first && *source == *self.shared.lock().now.picture.source {
                continue;
            }
            let mut picture = Arc::new(GraphPicture::new(source));
            let mut changed = self.changed(&picture);
            // A name, a kind or a dot back where it was shows at once. A
            // change that moves dots waits for the rest of its burst.
            if !first && !changed.is_empty() {
                let Some(latest) = self.settled() else { return };
                if let Some(latest) = latest {
                    picture = Arc::new(GraphPicture::new(latest));
                    changed = self.changed(&picture);
                }
            }
            let count = picture.graph.len();
            let too_many = changed.len() > MENDED.max(count / MENDED_PART);
            // Mended often enough, a picture is no longer the one its
            // files alone would give, so opening it starts again.
            let worn = first && self.known.mended as usize > MENDED.max(count / 4);
            let whole = too_many || worn;
            let places = if whole {
                self.pulled.clear();
                let tell = &mut |places: &[Point]| {
                    // A picture on screen stays until the new one is ready.
                    !first || self.tell(&picture, places, true)
                };
                let Some(places) = graph_layout::arrange(&picture.graph, tell) else {
                    return;
                };
                self.known.mended = 0;
                places
            } else {
                let before: Vec<Option<Point>> = picture
                    .graph
                    .ids
                    .iter()
                    .map(|id| {
                        let pulled = self.pulled.get(id).copied();
                        pulled.or_else(|| self.known.places.get(id).map(|place| place.at))
                    })
                    .collect();
                self.known.mended = self.known.mended.saturating_add(changed.len() as u32);
                if changed.is_empty() {
                    before.into_iter().map(Option::unwrap_or_default).collect()
                } else {
                    graph_layout::update(&picture.graph, &before, &changed)
                }
            };
            if !self.tell(&picture, &places, whole || first) {
                return;
            }
            self.remember(&picture, &places, whole);
            if (whole || !changed.is_empty())
                && let Some(cache) = &self.cache
                && let Err(error) = self.known.write(cache)
            {
                tracing::debug!(%error, "the graph's places weren't kept");
            }
            first = false;
        }
    }

    /// The next picture to place, or `None` once the page closed.
    fn next(&mut self) -> Option<Arc<Picture>> {
        let mut state = self.shared.lock();
        loop {
            if state.stopped {
                return None;
            }
            if let Some(wanted) = state.wanted.take() {
                self.pulled.extend(state.pulled.drain(..));
                return Some(wanted);
            }
            state = self
                .shared
                .changed
                .wait(state)
                .unwrap_or_else(|error| error.into_inner());
        }
    }

    /// Wait until pictures stop coming, and return the last, if any came.
    /// `None` once the page closed.
    #[allow(clippy::option_option, reason = "closed, nothing newer, or newer")]
    fn settled(&mut self) -> Option<Option<Arc<Picture>>> {
        let began = Instant::now();
        let mut latest = None;
        let mut state = self.shared.lock();
        loop {
            let wait = PAUSE.min(LONGEST_WAIT.saturating_sub(began.elapsed()));
            let (next, _) = self
                .shared
                .changed
                .wait_timeout_while(state, wait, |state| {
                    !state.stopped && state.wanted.is_none()
                })
                .unwrap_or_else(|error| error.into_inner());
            state = next;
            if state.stopped {
                return None;
            }
            match state.wanted.take() {
                Some(wanted) => latest = Some(wanted),
                None => break,
            }
            if began.elapsed() >= LONGEST_WAIT {
                break;
            }
        }
        self.pulled.extend(state.pulled.drain(..));
        Some(latest)
    }

    /// The dots that are new or have lines to others than before.
    fn changed(&self, picture: &GraphPicture) -> Vec<u32> {
        (0..picture.graph.len() as u32)
            .filter(|node| {
                let known = self.known.places.get(&picture.graph.ids[*node as usize]);
                known.is_none_or(|known| known.surroundings != picture.surroundings(*node))
            })
            .collect()
    }

    /// Show `places`. Returns false once the page closed.
    fn tell(&self, picture: &Arc<GraphPicture>, places: &[Point], whole: bool) -> bool {
        let mut state = self.shared.lock();
        state.now = Progress {
            version: state.now.version + 1,
            picture: picture.clone(),
            places: Arc::new(places.to_vec()),
            whole,
        };
        let open = !state.stopped;
        drop(state);
        (self.wake)();
        open
    }

    /// Take in the new places. A dot you pulled goes back next time the
    /// page opens, so its own place stays as it was.
    fn remember(&mut self, picture: &GraphPicture, places: &[Point], whole: bool) {
        // Dots left out for now, as by a switch, keep their places too,
        // while there's room.
        if whole || self.known.places.len() > plugin_host::MAX_DOTS {
            let here: HashSet<u64> = picture.graph.ids.iter().copied().collect();
            self.known.places.retain(|id, _| here.contains(id));
        }
        for (node, (id, at)) in picture.graph.ids.iter().zip(places).enumerate() {
            let mut at = *at;
            if let Some(pulled) = self.pulled.get_mut(id) {
                *pulled = at;
                at = self.known.places.get(id).map_or(at, |known| known.at);
            }
            let surroundings = picture.surroundings(node as u32);
            self.known.places.insert(*id, Place { at, surroundings });
        }
    }
}

/// What the cache starts with, which changes with its form.
const MARK: &[u8; 8] = b"noura-g1";

/// The bytes a dot takes in the cache.
const ENTRY: usize = 24;

impl Known {
    /// The places `cache` holds: none when it's missing, damaged or larger
    /// than a graph can be.
    fn read(cache: Option<&Path>) -> Self {
        let most = MARK.len() + 4 + plugin_host::MAX_DOTS * ENTRY;
        let bytes = cache.and_then(|path| {
            let size = std::fs::metadata(path).ok()?.len();
            (size <= most as u64).then(|| std::fs::read(path).ok())?
        });
        bytes
            .and_then(|bytes| Self::parse(&bytes))
            .unwrap_or_default()
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let rest = bytes.strip_prefix(MARK)?;
        let (mended, rest) = rest.split_first_chunk::<4>()?;
        let entries = rest.chunks_exact(ENTRY);
        if !entries.remainder().is_empty() {
            return None;
        }
        let mut places = HashMap::with_capacity(entries.len());
        for entry in entries {
            let (id, rest) = entry.split_first_chunk::<8>()?;
            let (surroundings, rest) = rest.split_first_chunk::<8>()?;
            let (x, rest) = rest.split_first_chunk::<4>()?;
            let (y, _) = rest.split_first_chunk::<4>()?;
            let at = [f32::from_le_bytes(*x), f32::from_le_bytes(*y)];
            // A place no layout gives would push the rest off the page.
            if at.iter().any(|side| !(-1e6..=1e6).contains(side)) {
                return None;
            }
            places.insert(
                u64::from_le_bytes(*id),
                Place {
                    at,
                    surroundings: u64::from_le_bytes(*surroundings),
                },
            );
        }
        Some(Self {
            places,
            mended: u32::from_le_bytes(*mended),
        })
    }

    /// Replace `cache`, which only you can read. It needs no flush to the
    /// disk: a lost cache costs one layout.
    fn write(&self, cache: &Path) -> std::io::Result<()> {
        let mut bytes = Vec::with_capacity(MARK.len() + 4 + self.places.len() * ENTRY);
        bytes.extend_from_slice(MARK);
        bytes.extend_from_slice(&self.mended.to_le_bytes());
        for (id, place) in self.places.iter().take(plugin_host::MAX_DOTS) {
            bytes.extend_from_slice(&id.to_le_bytes());
            bytes.extend_from_slice(&place.surroundings.to_le_bytes());
            bytes.extend_from_slice(&place.at[0].to_le_bytes());
            bytes.extend_from_slice(&place.at[1].to_le_bytes());
        }
        // Two windows may write at once, each to a file of its own.
        let next = cache.with_extension(format!("{:?}.next", std::thread::current().id()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let written = options
            .open(&next)
            .and_then(|mut file| std::io::Write::write_all(&mut file, &bytes))
            .and_then(|()| std::fs::rename(&next, cache));
        if written.is_err() {
            let _ = std::fs::remove_file(&next);
        }
        written
    }
}

/// `text` in lowercase without its accents, so `ete` finds `Été`.
pub fn folded(text: &str) -> String {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    text.nfd()
        .filter(|letter| !is_combining_mark(*letter))
        .flat_map(char::to_lowercase)
        .collect()
}

/// A number for `text` that stays the same on every device and run.
fn stable_hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl App {
    /// Start placing the graph of the plugin page `page_id`.
    pub fn start_graph(&self, page_id: &str, wake: Wake) -> GraphWork {
        let cache = self.workspace().and_then(|workspace| {
            let folder = workspace.engine().index_path().parent()?.to_owned();
            Some(folder.join(format!("graph-{:016x}.cache", stable_hash(page_id))))
        });
        GraphWork::start(cache, wake)
    }

    /// Open the file at `path` that a dot in a graph stands for, as a link
    /// to it in the file at `from` would. One the workspace doesn't hold
    /// gets the notice that offers to create it.
    pub fn open_graph_dot(&mut self, path: &str, from: Option<&str>, how: OpenAs) {
        let holds = plugin_host::WorkspacePath::new(path).is_ok()
            && self
                .workspace()
                .is_some_and(|workspace| workspace.engine().root().join(path).is_file());
        if holds {
            self.open_file(path, how);
            return;
        }
        if crate::links::is_external_link(path)
            || workspace_format::links::link_path(path).is_empty()
        {
            return;
        }
        let from = from.filter(|from| is_markdown(from)).unwrap_or_default();
        if let Some(links) = self.links_from(from) {
            self.follow_file_link(&links, path, how);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(files: usize, extra: &[(u32, u32)]) -> Arc<Picture> {
        let mut lines: Vec<(u32, u32)> = (1..files as u32).map(|file| (file, file / 4)).collect();
        lines.extend_from_slice(extra);
        Arc::new(Picture {
            kinds: vec![DotKind {
                id: "note".into(),
                label: "Notes".into(),
                color: None,
                shown: true,
            }],
            dots: (0..files)
                .map(|file| Dot {
                    id: format!("{file}.md"),
                    label: file.to_string(),
                    kind: 0,
                    path: Some(format!("{file}.md")),
                    faint: false,
                })
                .collect(),
            lines,
        })
    }

    /// Wait for a picture of `dots` dots that is done.
    fn placed(work: &GraphWork, dots: usize, after: u64) -> Progress {
        let start = Instant::now();
        let mut last = work.now();
        let mut since = Instant::now();
        loop {
            let now = work.now();
            if now.version != last.version {
                last = now;
                since = Instant::now();
            } else if last.version > after
                && last.places.len() == dots
                && since.elapsed() > Duration::from_millis(400)
            {
                return last;
            }
            assert!(start.elapsed() < Duration::from_secs(30), "never placed");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn work(cache: &Path) -> GraphWork {
        GraphWork::start(Some(cache.to_owned()), Box::new(|| ()))
    }

    #[test]
    fn a_graph_opens_where_it_was_and_survives_a_damaged_cache() {
        let folder = tempfile::tempdir().unwrap();
        let cache = folder.path().join("graph.cache");
        let source = picture(60, &[]);
        let mut first = work(&cache);
        first.show(&source);
        let before = placed(&first, 60, 0);
        drop(first);
        #[cfg(unix)]
        {
            let mode = std::fs::metadata(&cache).unwrap().permissions();
            let mode = std::os::unix::fs::PermissionsExt::mode(&mode);
            assert_eq!(mode & 0o777, 0o600);
        }
        let bytes = std::fs::read(&cache).unwrap();
        assert!(!bytes.windows(4).any(|part| part == b"9.md"));

        let mut again = work(&cache);
        again.show(&source);
        let after = placed(&again, 60, 0);
        // One picture, with no layout on the way.
        assert_eq!(after.version, 1);
        assert_eq!(after.places, before.places);
        drop(again);

        for damaged in [
            &b""[..],
            b"nonsense",
            &bytes[..bytes.len() - 3],
            &[&bytes[..28], &f32::NAN.to_le_bytes()[..], &bytes[32..]].concat(),
        ] {
            std::fs::write(&cache, damaged).unwrap();
            let mut anew = work(&cache);
            anew.show(&source);
            assert_eq!(placed(&anew, 60, 0).places, before.places);
        }
    }

    #[test]
    fn a_burst_of_changes_moves_dots_once_and_the_same_picture_never() {
        let folder = tempfile::tempdir().unwrap();
        let mut work = work(&folder.path().join("graph.cache"));
        work.show(&picture(100, &[]));
        let first = placed(&work, 100, 0);
        // Drawn again after a change that altered nothing here.
        work.show(&picture(100, &[]));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(work.now().version, first.version);

        for burst in 0..5 {
            work.show(&picture(101 + burst, &[]));
            std::thread::sleep(Duration::from_millis(20));
        }
        let after = placed(&work, 105, first.version);
        assert_eq!(after.version, first.version + 1);
        assert!(!after.whole);
        let still = first.places.iter().zip(after.places.iter());
        assert!(still.filter(|(before, now)| before == now).count() > 60);
    }

    #[test]
    fn a_dot_you_pulled_stays_until_the_page_opens_again() {
        let folder = tempfile::tempdir().unwrap();
        let cache = folder.path().join("graph.cache");
        let mut open = work(&cache);
        open.show(&picture(40, &[]));
        let first = placed(&open, 40, 0);
        let far = [900.0, -700.0];
        open.keep([(first.picture.graph.ids[39], far)]);
        open.show(&picture(41, &[]));
        let after = placed(&open, 41, first.version);
        assert_eq!(after.places[39], far);
        drop(open);

        let mut again = work(&cache);
        again.show(&picture(41, &[]));
        assert_eq!(placed(&again, 41, 0).places[39], first.places[39]);
    }

    #[test]
    fn letters_match_without_case_or_accents() {
        assert_eq!(folded("Été"), "ete");
        assert_eq!(folded("計画"), "計画");
    }
}
