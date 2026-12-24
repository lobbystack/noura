//! Where each dot of a plugin's graph goes: a deterministic force layout
//! that a background thread runs and any client draws. It knows nodes,
//! links and radii, and nothing about files or screens.
//!
//! [`arrange`] places a whole graph. Each group of linked nodes gets a
//! multilevel force layout of its own, so a change in one group never
//! moves another, and the groups then pack around the largest, with the
//! unlinked nodes in an even field around them all. The same graph gives
//! the same picture, whatever order its nodes come in.
//!
//! [`update`] keeps the picture of a graph that changed a little: only
//! the nodes near the change move. [`Drag`] moves one node and lets its
//! neighbours follow.
//!
//! # Why not a crate that exists
//!
//! Measured in December 2026 on an M4 Pro, in release builds, with a graph
//! of 5,000 nodes and 15,000 links:
//!
//! - This crate: 0.44 s, settled.
//! - `fa2`: 2.3 s. It can't hold a node still, so neither [`update`] nor
//!   [`Drag`] could build on it.
//! - `forcefield`: 2.5 s. It had one author and was about three months old.
//!
//! Neither of the two lays out a coarse graph before a fine one, which is
//! where most of the time goes. `examples/bench.rs` times this crate.

mod components;
mod drag;
mod forces;
mod multilevel;
mod pack;
mod tree;
mod update;

pub use drag::Drag;
pub use update::update;

/// A place on the plane, x to the right and y down.
pub type Point = [f32; 2];

/// What to lay out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Graph {
    /// Each node's identity, which stays the same from one layout to the
    /// next, such as a hash of a file's stable ID.
    pub ids: Vec<u64>,
    /// Each node's radius.
    pub radii: Vec<f32>,
    /// Pairs of node indexes, each pair once and no node with itself.
    pub links: Vec<[u32; 2]>,
}

impl Graph {
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// How many links each node has.
    pub fn degrees(&self) -> Vec<u32> {
        let mut degrees = vec![0; self.len()];
        for [a, b] in &self.links {
            degrees[*a as usize] += 1;
            degrees[*b as usize] += 1;
        }
        degrees
    }
}

/// Each node's neighbours, packed.
#[derive(Debug, Clone, Default)]
pub struct Neighbours {
    starts: Vec<u32>,
    nodes: Vec<u32>,
}

impl Neighbours {
    pub fn new(count: usize, links: &[[u32; 2]]) -> Self {
        let mut starts = vec![0u32; count + 1];
        for [a, b] in links {
            starts[*a as usize + 1] += 1;
            starts[*b as usize + 1] += 1;
        }
        for index in 0..count {
            starts[index + 1] += starts[index];
        }
        let mut next = starts.clone();
        let mut nodes = vec![0; links.len() * 2];
        for [a, b] in links {
            for (from, to) in [(*a, *b), (*b, *a)] {
                nodes[next[from as usize] as usize] = to;
                next[from as usize] += 1;
            }
        }
        Self { starts, nodes }
    }

    pub fn of(&self, node: u32) -> &[u32] {
        let node = node as usize;
        &self.nodes[self.starts[node] as usize..self.starts[node + 1] as usize]
    }
}

/// Place every node of `graph`. `progress` gets the picture so far a few
/// times on the way for a large graph, coarse first, and stops the work
/// when it returns false; `arrange` then returns `None`.
pub fn arrange(graph: &Graph, progress: &mut dyn FnMut(&[Point]) -> bool) -> Option<Vec<Point>> {
    let (groups, alone) = components::split(graph);
    let mut placed: Vec<Vec<Point>> = groups
        .iter()
        .map(|group| multilevel::seed(&group.graph))
        .collect();
    // The largest groups take nearly all the time, so they come first and
    // report as they go.
    for index in 0..groups.len() {
        let group = &groups[index].graph;
        let large = group.len() > 1_000;
        let mut stopped = false;
        let done = {
            let placed = &mut placed;
            multilevel::arrange(group, &mut |coarse| {
                if !large {
                    return true;
                }
                placed[index] = coarse.to_vec();
                let picture = pack::pack(graph, &groups, placed, &alone);
                stopped = !progress(&picture);
                !stopped
            })
        };
        placed[index] = done?;
    }
    Some(pack::pack(graph, &groups, &placed, &alone))
}

/// A well-mixed number from `seed`, for places that need no pattern.
fn mix(seed: u64) -> u64 {
    let mut value = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// Point `index` of a sunflower's head, `spacing` apart.
fn sunflower(index: usize, spacing: f32) -> Point {
    const GOLDEN_ANGLE: f32 = 2.399_963_1;
    let radius = spacing * (index as f32 + 0.5).sqrt();
    let angle = index as f32 * GOLDEN_ANGLE;
    [radius * angle.cos(), radius * angle.sin()]
}
