//! Lays out one group of linked nodes. It first merges nodes with their
//! neighbours into ever smaller graphs, places the smallest, then takes
//! the merges apart again and lets the forces settle each level. The
//! large shapes fall into place in milliseconds, and a large graph never
//! tangles as it would from a random start.

use crate::{Graph, Point, forces::Forces, mix, sunflower};

struct Level {
    masses: Vec<f32>,
    radii: Vec<f32>,
    links: Vec<(u32, u32, f32)>,
    /// The node of the next coarser level each node goes into.
    into: Vec<u32>,
}

/// A start for a group that hasn't been laid out yet.
pub(crate) fn seed(graph: &Graph) -> Vec<Point> {
    (0..graph.len()).map(|node| sunflower(node, 18.0)).collect()
}

/// Merge each node with one neighbour, and a leaf with its hub.
fn coarser(level: &mut Level) -> Option<Level> {
    let count = level.masses.len();
    let mut starts = vec![0u32; count + 1];
    for (a, b, _) in &level.links {
        starts[*a as usize + 1] += 1;
        starts[*b as usize + 1] += 1;
    }
    for node in 0..count {
        starts[node + 1] += starts[node];
    }
    let mut next = starts.clone();
    let mut near = vec![(0u32, 0.0f32); level.links.len() * 2];
    for (a, b, weight) in &level.links {
        for (from, to) in [(*a, *b), (*b, *a)] {
            near[next[from as usize] as usize] = (to, *weight);
            next[from as usize] += 1;
        }
    }
    let of = |node: usize| &near[starts[node] as usize..starts[node + 1] as usize];
    let mut order: Vec<u32> = (0..count as u32).collect();
    order.sort_by_key(|node| of(*node as usize).len());
    const FREE: u32 = u32::MAX;
    level.into = vec![FREE; count];
    let mut masses: Vec<f32> = Vec::new();
    let mut radii: Vec<f32> = Vec::new();
    for node in order {
        let node = node as usize;
        if level.into[node] != FREE {
            continue;
        }
        let near = of(node);
        let best = near
            .iter()
            .filter(|(other, _)| level.into[*other as usize] == FREE)
            .max_by(|(a, wa), (b, wb)| {
                let score = |other: u32, weight: f32| {
                    weight / (level.masses[other as usize] * of(other as usize).len() as f32)
                };
                score(*a, *wa).total_cmp(&score(*b, *wb)).then(b.cmp(a))
            });
        match (near, best) {
            // A leaf whose hub merged already joins it there.
            ([(hub, _)], None) => {
                let into = level.into[*hub as usize];
                level.into[node] = into;
                masses[into as usize] += level.masses[node];
            }
            (_, best) => {
                let into = masses.len() as u32;
                level.into[node] = into;
                masses.push(level.masses[node]);
                radii.push(level.radii[node]);
                if let Some((other, _)) = best {
                    let other = *other as usize;
                    level.into[other] = into;
                    masses[into as usize] += level.masses[other];
                    radii[into as usize] = level.radii[node].max(level.radii[other]);
                }
            }
        }
    }
    if masses.len() * 20 > count * 19 {
        return None;
    }
    let mut links: Vec<(u32, u32, f32)> = level
        .links
        .iter()
        .map(|(a, b, weight)| {
            let (a, b) = (level.into[*a as usize], level.into[*b as usize]);
            (a.min(b), a.max(b), *weight)
        })
        .filter(|(a, b, _)| a != b)
        .collect();
    links.sort_unstable_by_key(|(a, b, _)| (*a, *b));
    links.dedup_by(|gone, kept| {
        let same = (gone.0, gone.1) == (kept.0, kept.1);
        if same {
            kept.2 += gone.2;
        }
        same
    });
    Some(Level {
        masses,
        radii,
        links,
        into: Vec::new(),
    })
}

/// How many ticks a level of `count` nodes gets, and how hot it starts.
fn effort(count: usize, finest: bool, only: bool) -> (u32, f32) {
    let ticks = match count {
        0..=400 => 300,
        401..=1_500 => 160,
        1_501..=6_000 => 90,
        _ => 60,
    };
    match (finest, only) {
        (_, true) => (ticks, 1.0),
        (true, false) => (ticks, 0.5),
        (false, false) => (ticks / 2, 0.5),
    }
}

/// Place the nodes of `graph`, all linked together, around the origin.
/// `progress` gets every node's place after each coarse level and stops
/// the work when it returns false.
pub(crate) fn arrange(
    graph: &Graph,
    progress: &mut dyn FnMut(&[Point]) -> bool,
) -> Option<Vec<Point>> {
    let mut levels = vec![Level {
        masses: vec![1.0; graph.len()],
        radii: graph.radii.clone(),
        links: graph.links.iter().map(|[a, b]| (*a, *b, 1.0)).collect(),
        into: Vec::new(),
    }];
    while let Some(last) = levels.last_mut()
        && last.masses.len() > 24
        && let Some(level) = coarser(last)
    {
        levels.push(level);
    }
    let coarsest = levels.last()?.masses.len();
    let mut positions: Vec<Point> = (0..coarsest).map(|node| sunflower(node, 60.0)).collect();
    let depth = levels.len();
    for index in (0..depth).rev() {
        let level = &levels[index];
        if index + 1 < depth {
            positions = apart(level, &positions, index as u64);
        }
        let mut forces = Forces::new(positions, &level.masses, &level.radii, &level.links);
        let (ticks, heat) = effort(level.masses.len(), index == 0, depth == 1);
        forces.run(ticks, heat, 0.008);
        positions = forces.positions;
        if index > 0 {
            let mut all = positions.clone();
            for finer in (0..index).rev() {
                all = apart(&levels[finer], &all, finer as u64);
            }
            if !progress(&all) {
                return None;
            }
        }
    }
    level_out(&mut positions);
    Some(positions)
}

/// Each node of `level` near where the node it merged into stands.
fn apart(level: &Level, coarse: &[Point], salt: u64) -> Vec<Point> {
    level
        .into
        .iter()
        .enumerate()
        .map(|(node, into)| {
            let angle = (mix(node as u64 ^ (salt << 40)) % 6_283) as f32 / 1_000.0;
            let reach = 9.0 * level.masses[node].sqrt();
            let at = coarse[*into as usize];
            [at[0] + reach * angle.cos(), at[1] + reach * angle.sin()]
        })
        .collect()
}

/// Center the group and turn its longest way close to level, since a
/// window is wider than it is tall.
fn level_out(positions: &mut [Point]) {
    let count = positions.len() as f32;
    let (mut cx, mut cy) = (0.0, 0.0);
    for [x, y] in positions.iter() {
        cx += x / count;
        cy += y / count;
    }
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for [x, y] in positions.iter() {
        let (dx, dy) = (x - cx, y - cy);
        xx += dx * dx;
        yy += dy * dy;
        xy += dx * dy;
    }
    // A hair off level, so two linked files don't look ruled.
    let turn = -0.5 * (2.0 * xy).atan2(xx - yy) - 0.22;
    let (sin, cos) = turn.sin_cos();
    for point in positions.iter_mut() {
        let (dx, dy) = (point[0] - cx, point[1] - cy);
        *point = [dx * cos - dy * sin, dx * sin + dy * cos];
    }
}
