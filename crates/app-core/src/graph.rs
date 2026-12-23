//! The Graph page's picture: the workspace's files and links, placed by
//! `graph-layout` on a thread of its own while the window keeps drawing.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

pub use graph_layout::{Drag, Graph, Neighbours, Point, arrange};

use crate::App;

/// A dot of the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphFile {
    /// The file's title, or its name for a file that isn't Markdown.
    pub label: String,
    /// Its path, or `None` for one that a link names and doesn't exist.
    pub path: Option<String>,
    /// Its object's type, such as `note`, or `file`.
    pub kind: String,
}

/// The files, their links, and where each file goes.
#[derive(Debug, Default)]
pub struct GraphPicture {
    pub files: Vec<GraphFile>,
    pub graph: Graph,
    pub degrees: Vec<u32>,
    pub near: Neighbours,
}

/// A layout that runs in the background. Dropping it stops the thread.
pub struct GraphWork {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    stopped: AtomicBool,
    now: Mutex<Progress>,
}

/// How far a layout has come.
#[derive(Clone, Default)]
pub struct Progress {
    /// Changes with each new set of places.
    pub version: u64,
    pub picture: Arc<GraphPicture>,
    pub places: Arc<Vec<Point>>,
    pub done: bool,
}

/// A dot's radius for its number of links.
pub fn radius(links: u32) -> f32 {
    (3.1 + 1.8 * (links as f32).sqrt()).min(20.0)
}

impl GraphPicture {
    pub fn new(files: Vec<GraphFile>, links: Vec<[u32; 2]>, ids: Vec<u64>) -> Self {
        let mut graph = Graph {
            ids,
            radii: Vec::new(),
            links,
        };
        let degrees = graph.degrees();
        graph.radii = degrees.iter().map(|links| radius(*links)).collect();
        let near = Neighbours::new(graph.len(), &graph.links);
        Self {
            files,
            graph,
            degrees,
            near,
        }
    }
}

impl GraphWork {
    /// Place the picture `read` returns, on a thread of its own.
    pub fn start(read: impl FnOnce() -> Option<GraphPicture> + Send + 'static) -> Self {
        let shared = Arc::<Shared>::default();
        let work = shared.clone();
        let run = move || {
            let picture = Arc::new(read().unwrap_or_default());
            let tell = |places: &[Point], done| {
                let mut now = work.now.lock().unwrap_or_else(|error| error.into_inner());
                *now = Progress {
                    version: now.version + 1,
                    picture: picture.clone(),
                    places: Arc::new(places.to_vec()),
                    done,
                };
                !work.stopped.load(Ordering::Relaxed)
            };
            if let Some(places) =
                graph_layout::arrange(&picture.graph, &mut |places| tell(places, false))
            {
                tell(&places, true);
            }
        };
        if let Err(error) = std::thread::Builder::new().name("graph".into()).spawn(run) {
            tracing::warn!(%error, "the graph's thread didn't start");
        }
        Self { shared }
    }

    pub fn now(&self) -> Progress {
        self.shared
            .now
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }
}

impl Drop for GraphWork {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Relaxed);
    }
}

/// A number for `text` that stays the same on every device and run.
fn stable_hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl App {
    /// Read the open workspace's files and links and place them, in the
    /// background.
    pub fn start_graph(&self) -> Option<GraphWork> {
        let engine = self.workspace()?.shared_engine();
        Some(GraphWork::start(move || {
            let graph = engine
                .link_graph()
                .inspect_err(|error| tracing::warn!(%error, "the graph's links weren't read"))
                .ok()?;
            let ids = graph
                .files
                .iter()
                .map(|file| stable_hash(file.object_id.as_deref().unwrap_or(&file.path)))
                .collect();
            let files = graph
                .files
                .into_iter()
                .map(|file| {
                    let name = file.path.rsplit('/').next().unwrap_or(&file.path);
                    GraphFile {
                        label: name.strip_suffix(".md").unwrap_or(name).to_owned(),
                        kind: match (&file.object_type, file.path.ends_with(".md")) {
                            (Some(kind), _) => kind.clone(),
                            (None, true) => "note".to_owned(),
                            (None, false) if file.missing => "missing".to_owned(),
                            (None, false) => "file".to_owned(),
                        },
                        path: (!file.missing).then_some(file.path),
                    }
                })
                .collect();
            let links = graph.links.iter().map(|(a, b)| [*a, *b]).collect();
            Some(GraphPicture::new(files, links, ids))
        }))
    }
}
