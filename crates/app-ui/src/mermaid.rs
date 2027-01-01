//! Mermaid diagram rendering backed by `mermaid-rs-renderer` (pure Rust,
//! MIT), rasterized off the UI thread through `app-ui`'s existing
//! `resvg`/`tiny-skia` pipeline and safe SVG options into bounded caches.

use std::collections::{HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
#[cfg(test)]
use std::time::{Duration, Instant};

use editor_egui::{DiagramMetrics, DiagramRenderer};
use egui::{ColorImage, Context, Rect, TextureHandle, TextureOptions, Ui, pos2};
use mermaid_rs_renderer::{RenderOptions, Theme};
use resvg::{tiny_skia, usvg};

/// Maximum raw Mermaid source accepted from a note before falling back to raw code.
const MAX_DIAGRAM_BYTES: usize = 64 * 1024;
/// Maximum SVG byte length handed to `usvg`.
const MAX_SVG_BYTES: usize = 4 * 1024 * 1024;
/// Maximum cached entries per renderer table.
const MAX_CACHE_ENTRIES: usize = 128;
/// Maximum queued background jobs across all open note editors.
const MAX_PENDING_JOBS: usize = 64;
/// Maximum width or height (in physical pixels) of a rasterized diagram.
const MAX_TEXTURE_DIM: u32 = 4_096;
/// Maximum pixel count of a rasterized diagram (~16 MiB RGBA).
const MAX_TEXTURE_PIXELS: u64 = 4_000_000;
/// Maximum logical width or height (in points) accepted from SVG output.
const MAX_LOGICAL_DIM: f32 = 8_192.0;

fn diagram_theme(dark_mode: bool) -> Theme {
    let mut theme = Theme::modern();
    if dark_mode {
        // Matches EditorTheme::dark().muted so the diagram blends into the code card.
        theme.background = "#18181D".to_owned();
        theme.primary_color = "#23232B".to_owned();
        theme.primary_text_color = "#F4F4F5".to_owned();
        theme.primary_border_color = "#52525B".to_owned();
        theme.line_color = "#A1A1AA".to_owned();
        theme.secondary_color = "#27272A".to_owned();
        theme.tertiary_color = "#1F1F24".to_owned();
        theme.edge_label_background = "#18181D".to_owned();
        theme.cluster_background = "#1E1E24".to_owned();
        theme.cluster_border = "#3F3F46".to_owned();
        theme.sequence_actor_fill = "#23232B".to_owned();
        theme.sequence_actor_border = "#52525B".to_owned();
        theme.sequence_actor_line = "#71717A".to_owned();
        theme.sequence_note_fill = "#2E251A".to_owned();
        theme.sequence_note_border = "#B45309".to_owned();
        theme.sequence_activation_fill = "#27272A".to_owned();
        theme.sequence_activation_border = "#52525B".to_owned();
        theme.text_color = "#F4F4F5".to_owned();
        theme.pie_title_text_color = "#F4F4F5".to_owned();
        theme.pie_legend_text_color = "#E4E4E7".to_owned();
        theme.pie_stroke_color = "#18181D".to_owned();
        theme.pie_outer_stroke_color = "#52525B".to_owned();
    } else {
        // Matches EditorTheme::light().muted so the diagram blends into the code card.
        theme.background = "#F4F4F7".to_owned();
        theme.primary_color = "#FFFFFF".to_owned();
        theme.primary_text_color = "#0F172A".to_owned();
        theme.primary_border_color = "#94A3B8".to_owned();
        theme.line_color = "#64748B".to_owned();
        theme.secondary_color = "#E2E8F0".to_owned();
        theme.tertiary_color = "#F8FAFC".to_owned();
        theme.edge_label_background = "#F4F4F7".to_owned();
        theme.cluster_background = "#E8EAF0".to_owned();
        theme.cluster_border = "#CBD5E1".to_owned();
        theme.sequence_actor_fill = "#FFFFFF".to_owned();
        theme.sequence_actor_border = "#94A3B8".to_owned();
        theme.sequence_actor_line = "#64748B".to_owned();
        theme.text_color = "#0F172A".to_owned();
    }
    theme
}

fn is_valid_input(source: &str) -> bool {
    !source.trim().is_empty() && source.len() <= MAX_DIAGRAM_BYTES
}

struct BoundedMap<K, V> {
    map: HashMap<K, V>,
    order: VecDeque<K>,
    limit: usize,
}

impl<K: Eq + std::hash::Hash + Clone, V> BoundedMap<K, V> {
    fn new(limit: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            limit,
        }
    }

    fn get(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    fn insert(&mut self, key: K, value: V) {
        if !self.map.contains_key(&key) {
            if self.order.len() >= self.limit
                && let Some(oldest) = self.order.pop_front()
            {
                self.map.remove(&oldest);
            }
            self.order.push_back(key.clone());
        }
        self.map.insert(key, value);
    }

    fn remove(&mut self, key: &K) -> Option<V> {
        if let Some(val) = self.map.remove(key) {
            self.order.retain(|k| k != key);
            return Some(val);
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct MeasureKey {
    source: String,
    dark_mode: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct RasterKey {
    source: String,
    dark_mode: bool,
    ppi_bits: u32,
}

struct Rasterized {
    pixmap: tiny_skia::Pixmap,
    width: u32,
    height: u32,
}

enum MeasureSlot {
    Pending,
    Ready(Option<DiagramMetrics>),
}

enum RasterSlot {
    Pending,
    Ready(Option<Rasterized>),
}

struct RendererState {
    measures: BoundedMap<MeasureKey, MeasureSlot>,
    rasters: BoundedMap<RasterKey, RasterSlot>,
    last_ppi: f32,
    in_flight: usize,
}

struct Shared {
    state: Mutex<RendererState>,
    idle: Condvar,
    seq: AtomicU64,
    ctx: Context,
}

struct RenderJob {
    target: Weak<Shared>,
    source: String,
    dark_mode: bool,
    ppi: f32,
    update_measure: bool,
}

struct Worker {
    queue: Mutex<VecDeque<RenderJob>>,
    available: Condvar,
}

static WORKER: OnceLock<Arc<Worker>> = OnceLock::new();

fn render_diagram_job(
    source: &str,
    dark_mode: bool,
    ppi: f32,
) -> Option<(DiagramMetrics, Rasterized)> {
    if !is_valid_input(source) || !ppi.is_finite() || ppi <= 0.0 {
        return None;
    }
    let options = RenderOptions {
        theme: diagram_theme(dark_mode),
        ..RenderOptions::default()
    };
    let svg = mermaid_rs_renderer::render_with_options(source, options).ok()?;
    if svg.len() > MAX_SVG_BYTES {
        return None;
    }
    let fonts = crate::image_decoders::system_fonts();
    let tree =
        usvg::Tree::from_data(svg.as_bytes(), &crate::image_decoders::svg_options(fonts)).ok()?;
    let size = tree.size();
    let logical_w = size.width();
    let logical_h = size.height();
    if !logical_w.is_finite()
        || !logical_h.is_finite()
        || logical_w <= 0.0
        || logical_h <= 0.0
        || logical_w > MAX_LOGICAL_DIM
        || logical_h > MAX_LOGICAL_DIM
    {
        return None;
    }

    let mut target_w = (logical_w * ppi).round();
    let mut target_h = (logical_h * ppi).round();
    let max_side = target_w.max(target_h);
    if max_side > MAX_TEXTURE_DIM as f32 {
        let clamp_scale = MAX_TEXTURE_DIM as f32 / max_side;
        target_w = (target_w * clamp_scale).round();
        target_h = (target_h * clamp_scale).round();
    }
    let pixels = f64::from(target_w) * f64::from(target_h);
    if pixels > MAX_TEXTURE_PIXELS as f64 {
        let clamp_scale = (MAX_TEXTURE_PIXELS as f64 / pixels).sqrt() as f32;
        target_w = (target_w * clamp_scale).round();
        target_h = (target_h * clamp_scale).round();
    }
    let target_w = target_w.max(1.0) as u32;
    let target_h = target_h.max(1.0) as u32;

    let mut pixmap = tiny_skia::Pixmap::new(target_w, target_h)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(target_w as f32 / logical_w, target_h as f32 / logical_h),
        &mut pixmap.as_mut(),
    );

    Some((
        DiagramMetrics {
            width: logical_w,
            height: logical_h,
        },
        Rasterized {
            pixmap,
            width: target_w,
            height: target_h,
        },
    ))
}

fn worker() -> Arc<Worker> {
    Arc::clone(WORKER.get_or_init(|| {
        let w = Arc::new(Worker {
            queue: Mutex::new(VecDeque::new()),
            available: Condvar::new(),
        });
        let runner = Arc::clone(&w);
        let _ = std::thread::Builder::new()
            .name("noura-mermaid-render".to_owned())
            .spawn(move || {
                loop {
                    let job = {
                        let mut queue = runner.queue.lock().unwrap_or_else(|e| e.into_inner());
                        loop {
                            if let Some(job) = queue.pop_front() {
                                break job;
                            }
                            queue = runner
                                .available
                                .wait(queue)
                                .unwrap_or_else(|e| e.into_inner());
                        }
                    };

                    let Some(shared) = job.target.upgrade() else {
                        continue;
                    };
                    let outcome = catch_unwind(AssertUnwindSafe(|| {
                        render_diagram_job(&job.source, job.dark_mode, job.ppi)
                    }))
                    .ok()
                    .flatten();

                    let (metrics, raster) = match outcome {
                        Some((m, r)) => (Some(m), Some(r)),
                        None => (None, None),
                    };

                    {
                        let mut st = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                        if job.update_measure {
                            st.measures.insert(
                                MeasureKey {
                                    source: job.source.clone(),
                                    dark_mode: job.dark_mode,
                                },
                                MeasureSlot::Ready(metrics),
                            );
                        }
                        st.rasters.insert(
                            RasterKey {
                                source: job.source,
                                dark_mode: job.dark_mode,
                                ppi_bits: job.ppi.to_bits(),
                            },
                            RasterSlot::Ready(raster),
                        );
                        st.in_flight = st.in_flight.saturating_sub(1);
                        if st.in_flight == 0 {
                            shared.idle.notify_all();
                        }
                    }
                    shared.seq.fetch_add(1, Ordering::Release);
                    shared.ctx.request_repaint();
                }
            });
        w
    }))
}

fn enqueue_job(job: RenderJob) -> bool {
    let w = worker();
    let mut queue = w.queue.lock().unwrap_or_else(|e| e.into_inner());
    if queue.len() >= MAX_PENDING_JOBS {
        return false;
    }
    queue.push_back(job);
    w.available.notify_one();
    true
}

/// Renders Mermaid diagrams off the UI thread via `mermaid-rs-renderer` and
/// `resvg`/`tiny-skia` into bounded caches and egui textures.
pub struct SvgMermaidRenderer {
    shared: Arc<Shared>,
    textures: Mutex<BoundedMap<RasterKey, TextureHandle>>,
}

impl SvgMermaidRenderer {
    pub fn new(ctx: Context) -> Self {
        let last_ppi = ctx.pixels_per_point().max(1.0);
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(RendererState {
                    measures: BoundedMap::new(MAX_CACHE_ENTRIES),
                    rasters: BoundedMap::new(MAX_CACHE_ENTRIES),
                    last_ppi,
                    in_flight: 0,
                }),
                idle: Condvar::new(),
                seq: AtomicU64::new(0),
                ctx,
            }),
            textures: Mutex::new(BoundedMap::new(MAX_CACHE_ENTRIES)),
        }
    }

    #[cfg(test)]
    pub(crate) fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        while st.in_flight > 0 {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            let (next, wait) = self
                .shared
                .idle
                .wait_timeout(st, remaining)
                .unwrap_or_else(|e| e.into_inner());
            st = next;
            if wait.timed_out() && st.in_flight > 0 {
                return false;
            }
        }
        true
    }
}

impl DiagramRenderer for SvgMermaidRenderer {
    fn measure(&self, source: &str, dark_mode: bool) -> Option<DiagramMetrics> {
        let mkey = MeasureKey {
            source: source.to_owned(),
            dark_mode,
        };

        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        match st.measures.get(&mkey) {
            Some(MeasureSlot::Ready(metrics)) => return *metrics,
            Some(MeasureSlot::Pending) => return None,
            None => {}
        }

        if !is_valid_input(source) {
            st.measures.insert(mkey, MeasureSlot::Ready(None));
            return None;
        }

        let ppi = st.last_ppi;
        let rkey = RasterKey {
            source: source.to_owned(),
            dark_mode,
            ppi_bits: ppi.to_bits(),
        };
        st.measures.insert(mkey.clone(), MeasureSlot::Pending);
        st.rasters.insert(rkey.clone(), RasterSlot::Pending);
        st.in_flight += 1;
        let job = RenderJob {
            target: Arc::downgrade(&self.shared),
            source: source.to_owned(),
            dark_mode,
            ppi,
            update_measure: true,
        };
        if !enqueue_job(job) {
            st.measures.remove(&mkey);
            st.rasters.remove(&rkey);
            st.in_flight = st.in_flight.saturating_sub(1);
        }
        None
    }

    fn show(&self, ui: &mut Ui, source: &str, dark_mode: bool, rect: Rect) {
        let ppi = ui.ctx().pixels_per_point().max(1.0);
        let key = RasterKey {
            source: source.to_owned(),
            dark_mode,
            ppi_bits: ppi.to_bits(),
        };

        let existing = {
            let textures = self.textures.lock().unwrap_or_else(|e| e.into_inner());
            textures.get(&key).cloned()
        };

        let texture = if let Some(tex) = existing {
            Some(tex)
        } else {
            let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            st.last_ppi = ppi;
            let ready = match st.rasters.get(&key) {
                Some(RasterSlot::Ready(Some(_))) => match st.rasters.remove(&key) {
                    Some(RasterSlot::Ready(Some(raster))) => Some(raster),
                    _ => None,
                },
                Some(RasterSlot::Ready(None)) | Some(RasterSlot::Pending) => None,
                None => {
                    if is_valid_input(source) {
                        st.rasters.insert(key.clone(), RasterSlot::Pending);
                        st.in_flight += 1;
                        let job = RenderJob {
                            target: Arc::downgrade(&self.shared),
                            source: source.to_owned(),
                            dark_mode,
                            ppi,
                            update_measure: false,
                        };
                        if !enqueue_job(job) {
                            st.rasters.remove(&key);
                            st.in_flight = st.in_flight.saturating_sub(1);
                        }
                    }
                    None
                }
            };
            drop(st);
            ready.map(|raster| {
                let image = ColorImage::from_rgba_premultiplied(
                    [raster.width as usize, raster.height as usize],
                    raster.pixmap.data(),
                );
                let handle =
                    ui.ctx()
                        .load_texture("noura_mermaid_svg", image, TextureOptions::LINEAR);
                let mut textures = self.textures.lock().unwrap_or_else(|e| e.into_inner());
                textures.insert(key, handle.clone());
                handle
            })
        };

        if let Some(texture) = texture {
            ui.painter().image(
                texture.id(),
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
    }

    fn seq(&self) -> u64 {
        self.shared.seq.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_flowchart_and_sequence_in_light_and_dark() {
        let cases = [
            "flowchart LR\n  A[Start] --> B{Check}\n  B -->|Yes| C[Done]",
            "sequenceDiagram\n  Alice->>Bob: Hello\n  Bob-->>Alice: Hi",
            "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Running: start",
        ];
        for src in cases {
            for dark in [false, true] {
                let (metrics, raster) =
                    render_diagram_job(src, dark, 2.0).expect("diagram should render");
                assert!(metrics.width > 10.0 && metrics.height > 10.0);
                assert!(raster.width > 10 && raster.height > 10);
                assert!(raster.pixmap.data().iter().any(|&b| b != 0));
            }
        }
    }

    #[test]
    fn renders_styled_subgraph_flowchart() {
        let src = r#"flowchart TD
    %% Styling
    classDef intake fill:#1e293b,stroke:#38bdf8,stroke-width:2px,color:#f8fafc
    classDef swarm fill:#1e1b4b,stroke:#818cf8,stroke-width:2px,color:#f8fafc
    classDef gate fill:#064e3b,stroke:#34d399,stroke-width:2px,color:#f8fafc
    classDef judge fill:#451a03,stroke:#fbbf24,stroke-width:2px,color:#f8fafc

    subgraph Intake ["1. Intake & Planning"]
        Prompt([User Prompt / Issue]) --> Spec[Spec & PRD Generator]
        Spec --> Orch{Swarm Orchestrator}
    end

    subgraph Execution ["2. Parallel Execution Swarm (Git Worktrees)"]
        Orch -->|Task Graph| W1[Forger Agent 1<br/>Core Logic]
        Orch -->|Task Graph| W2[Forger Agent 2<br/>UI / API]
        Orch -->|Test Spec| T1[Destroyer Agent<br/>Adversarial & E2E Tests]
    end

    subgraph Verification ["3. Deterministic Quality Gates"]
        W1 & W2 & T1 --> Merge[Worktree Reconciler]
        Merge --> Gate{Automated Gatekeeper<br/>Build • Lint • Test • Security}
        Gate -->|Fail + Logs| Orch
    end

    subgraph Release ["4. Final Review & Ship"]
        Gate -->|Pass| Judge{Senior Architect<br/>Judge / Overlord}
        Judge -->|Reject + Critique| Orch
        Judge -->|Approve| Artifact([Signed Binary / Release])
    end

    class Prompt,Spec,Orch intake
    class W1,W2,T1,Merge swarm
    class Gate gate
    class Judge,Artifact judge"#;
        for dark in [false, true] {
            let (metrics, raster) = render_diagram_job(src, dark, 2.0)
                .expect("styled subgraph flowchart should render");
            assert!(metrics.width > 100.0 && metrics.height > 100.0);
            assert!(raster.width > 100 && raster.height > 100);
        }
    }

    #[test]
    fn rejects_invalid_empty_and_oversized_diagrams() {
        assert!(render_diagram_job("", false, 1.0).is_none());
        assert!(render_diagram_job("   \n\t  ", false, 1.0).is_none());
        assert!(render_diagram_job("not a valid mermaid diagram {{{", false, 1.0).is_none());
        let huge = "flowchart LR\n".to_owned() + &"A-->B\n".repeat(MAX_DIAGRAM_BYTES / 5);
        assert!(render_diagram_job(&huge, false, 1.0).is_none());
    }

    #[test]
    fn renderer_queues_and_caches_off_ui_thread() {
        let ctx = Context::default();
        let renderer = SvgMermaidRenderer::new(ctx);
        let src = "flowchart TD\n  A[Idea] --> B[Plan]";
        assert!(renderer.measure(src, false).is_none());
        assert!(renderer.wait_idle(Duration::from_secs(10)));
        let metrics = renderer
            .measure(src, false)
            .expect("metrics ready after worker completes");
        assert!(metrics.width > 0.0 && metrics.height > 0.0);
        assert!(renderer.seq() >= 1);

        let bad = "definitely invalid %%% mermaid";
        assert!(renderer.measure(bad, false).is_none());
        assert!(renderer.wait_idle(Duration::from_secs(10)));
        assert!(renderer.measure(bad, false).is_none());
    }
}
