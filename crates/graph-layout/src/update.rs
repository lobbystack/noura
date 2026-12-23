//! Keeps the picture of a graph that changed.

use crate::{Graph, Neighbours, Point, forces::Forces, sunflower};

/// Place the nodes of `graph` that `before` has no place for, near what
/// they link to, and let only what surrounds a change settle. `changed`
/// lists the nodes whose links changed. Every other node stays exactly
/// where it was.
pub fn update(graph: &Graph, before: &[Option<Point>], changed: &[u32]) -> Vec<Point> {
    let near = Neighbours::new(graph.len(), &graph.links);
    let mut places = before.to_vec();
    let mut waiting: Vec<u32> = (0..graph.len() as u32)
        .filter(|node| places[*node as usize].is_none())
        .collect();
    waiting.sort_unstable_by_key(|node| graph.ids[*node as usize]);
    let mut moving = vec![false; graph.len()];
    for node in changed.iter().chain(&waiting) {
        if !near.of(*node).is_empty() {
            moving[*node as usize] = true;
            for other in near.of(*node).iter().take(200) {
                moving[*other as usize] = near.of(*other).len() < 12;
            }
        }
    }
    // A new node starts between the files it links to, and one that links
    // only to new nodes waits for them.
    let mut turn = 0;
    while !waiting.is_empty() {
        let count = waiting.len();
        waiting.retain(|node| {
            let known: Vec<Point> = near
                .of(*node)
                .iter()
                .filter_map(|other| places[*other as usize])
                .collect();
            if known.is_empty() {
                return true;
            }
            let share = 1.0 / known.len() as f32;
            let [ox, oy] = sunflower(*node as usize % 40, 6.0);
            places[*node as usize] = Some([
                known.iter().map(|at| at[0] * share).sum::<f32>() + ox,
                known.iter().map(|at| at[1] * share).sum::<f32>() + oy,
            ]);
            false
        });
        if waiting.len() == count {
            // Nothing it links to has a place: the next free one in the
            // field.
            let node = waiting.remove(0);
            places[node as usize] = Some(loop {
                let [x, y] = sunflower(turn, 19.0);
                let at = [x * 1.14, y / 1.14];
                turn += 1;
                let free = places
                    .iter()
                    .flatten()
                    .all(|other| (other[0] - at[0]).hypot(other[1] - at[1]) > 17.0);
                if free {
                    break at;
                }
            });
        }
    }
    let positions: Vec<Point> = places.into_iter().map(Option::unwrap_or_default).collect();
    if !moving.contains(&true) {
        return positions;
    }
    let links: Vec<(u32, u32, f32)> = graph.links.iter().map(|[a, b]| (*a, *b, 1.0)).collect();
    let masses = vec![1.0; graph.len()];
    let mut forces = Forces::new(positions, &masses, &graph.radii, &links).only(moving);
    forces.run(80, 0.4, 0.01);
    forces.positions
}
