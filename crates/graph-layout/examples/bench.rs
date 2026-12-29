//! Times the layout on made-up workspaces and draws each as an SVG:
//! `cargo run --release -p graph-layout --example bench -- out-folder`.

use std::{fmt::Write as _, time::Instant};

use graph_layout::{Graph, arrange};

fn random(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

/// Files in topics: most link to their topic's hubs, some to each other,
/// a few across topics, and one in eight to nothing.
pub fn workspace(files: usize, links: usize) -> Graph {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let topics = (files as f64).powf(0.52).ceil() as usize;
    let linked = files - files / 8;
    let mut pairs = std::collections::BTreeSet::new();
    let mut guard = 0;
    while pairs.len() < links && guard < links * 30 {
        guard += 1;
        let a = (random(&mut state) * linked as f64) as usize;
        let topic = if random(&mut state) < 0.93 {
            a % topics
        } else {
            (random(&mut state) * topics as f64) as usize
        };
        let size = linked / topics;
        let b = topic + topics * ((random(&mut state).powi(4) * size as f64) as usize);
        if a != b && b < linked {
            pairs.insert([a.min(b) as u32, a.max(b) as u32]);
        }
    }
    let mut graph = Graph {
        ids: (0..files as u64).map(|id| id * 7_919 % 1_000_003).collect(),
        radii: Vec::new(),
        links: pairs.into_iter().collect(),
    };
    graph.radii = graph
        .degrees()
        .iter()
        .map(|degree| (3.4 + 1.5 * (*degree as f32).sqrt()).min(17.0))
        .collect();
    graph
}

fn main() {
    let folder = std::env::args().nth(1);
    for (files, links) in [
        (5, 5),
        (50, 70),
        (500, 1_100),
        (2_000, 5_000),
        (5_000, 15_000),
        (20_000, 60_000),
    ] {
        let graph = workspace(files, links);
        let start = Instant::now();
        let mut first = None;
        let placed = arrange(&graph, &mut |_| {
            first.get_or_insert_with(|| start.elapsed());
            true
        })
        .unwrap_or_default();
        println!(
            "{files} files, {} links: {:.1?}, first picture after {:.1?}",
            graph.links.len(),
            start.elapsed(),
            first.unwrap_or_else(|| start.elapsed())
        );
        let Some(folder) = &folder else { continue };
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for at in &placed {
            for axis in 0..2 {
                low[axis] = low[axis].min(at[axis] - 30.0);
                high[axis] = high[axis].max(at[axis] + 30.0);
            }
        }
        let (width, height) = (high[0] - low[0], high[1] - low[1]);
        let mut svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1400' height='{}' viewBox='{} {} {width} {height}'><rect x='{}' y='{}' width='100%' height='100%' fill='#fafafa'/><g stroke='#0002' stroke-width='1'>",
            1400.0 * height / width,
            low[0],
            low[1],
            low[0],
            low[1]
        );
        for [a, b] in &graph.links {
            let (a, b) = (placed[*a as usize], placed[*b as usize]);
            let _ = write!(svg, "<path d='M{} {}L{} {}'/>", a[0], a[1], b[0], b[1]);
        }
        svg.push_str("</g><g fill='#6663d8'>");
        for (at, radius) in placed.iter().zip(&graph.radii) {
            let _ = write!(svg, "<circle cx='{}' cy='{}' r='{radius}'/>", at[0], at[1]);
        }
        svg.push_str("</g></svg>");
        let _ = std::fs::write(format!("{folder}/{files}.svg"), svg);
    }
}
