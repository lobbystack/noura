//! Puts the groups together in one picture: the largest in the middle,
//! the others in the nearest free places around it, and the unlinked
//! nodes in an even field around them all.

use std::collections::HashSet;

use crate::{Graph, Point, components::Group, mix, sunflower};

/// The side of a square of the plane that a group takes or leaves free.
const SQUARE: f32 = 14.0;
/// The clear space around a group.
const ROOM: f32 = 40.0;
/// How far apart unlinked nodes stand.
const FIELD: f32 = 19.0;
/// How much wider than tall the picture grows.
const WIDER: f32 = 1.3;
const SECTORS: usize = 72;

fn square(point: Point) -> (i32, i32) {
    (
        (point[0] / SQUARE).floor() as i32,
        (point[1] / SQUARE).floor() as i32,
    )
}

/// The squares `points` take, with `room` around them.
fn squares(points: &[Point], links: &[[u32; 2]], room: f32) -> HashSet<(i32, i32)> {
    let around = (room / SQUARE).ceil() as i32;
    let mut taken = HashSet::new();
    let mut take = |point: Point| {
        let (x, y) = square(point);
        for dx in -around..=around {
            for dy in -around..=around {
                taken.insert((x + dx, y + dy));
            }
        }
    };
    for point in points {
        take(*point);
    }
    // A long link takes the room it crosses too.
    for [a, b] in links {
        let (a, b) = (points[*a as usize], points[*b as usize]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let steps = (length / (SQUARE * 2.0)) as i32;
        for step in 1..steps {
            let along = step as f32 / steps as f32;
            take([a[0] + (b[0] - a[0]) * along, a[1] + (b[1] - a[1]) * along]);
        }
    }
    taken
}

pub(crate) fn pack(
    graph: &Graph,
    groups: &[Group],
    placed: &[Vec<Point>],
    alone: &[u32],
) -> Vec<Point> {
    let mut picture = vec![[0.0; 2]; graph.len()];
    let mut taken: HashSet<(i32, i32)> = HashSet::new();
    // Where the search for a free place starts: smaller groups never fit
    // much nearer than larger ones did.
    let mut first = 0usize;
    for (index, (group, points)) in groups.iter().zip(placed).enumerate() {
        let mut shape: Vec<(i32, i32)> = squares(points, &group.graph.links, 0.0)
            .into_iter()
            .collect();
        shape.sort_unstable();
        let mut offset = [0.0; 2];
        if index > 0 {
            for step in first.. {
                let [x, y] = sunflower(step, SQUARE * 0.8);
                let (dx, dy) = square([x * WIDER, y]);
                if shape
                    .iter()
                    .all(|(x, y)| !taken.contains(&(x + dx, y + dy)))
                {
                    offset = [dx as f32 * SQUARE, dy as f32 * SQUARE];
                    first = step / 2;
                    break;
                }
            }
        }
        let (dx, dy) = square([offset[0] + SQUARE / 2.0, offset[1] + SQUARE / 2.0]);
        let wide = squares(points, &group.graph.links, ROOM);
        taken.extend(wide.iter().map(|(x, y)| (x + dx, y + dy)));
        for (node, point) in group.nodes.iter().zip(points) {
            picture[*node as usize] = [point[0] + offset[0], point[1] + offset[1]];
        }
    }
    if alone.is_empty() {
        return picture;
    }
    // The field follows the groups' outline: of an even spread of places,
    // the ones just outside it.
    let edge = edge(&taken);
    let within = edge.iter().copied().fold(0.0, f32::max);
    let enough = (within / FIELD).powi(2) as usize * 2 + alone.len() * 5 + 40;
    let mut free: Vec<(f32, usize, Point)> = (0..enough)
        .filter_map(|step| {
            let at = sunflower(step, FIELD);
            let sector = (at[1].atan2(at[0]) + std::f32::consts::PI) / std::f32::consts::TAU
                * SECTORS as f32;
            let (low, part) = (sector.floor() as usize % SECTORS, sector.fract());
            let edge = edge[low] * (1.0 - part) + edge[(low + 1) % SECTORS] * part;
            let beyond = at[0].hypot(at[1]) - edge;
            (beyond > 0.0).then_some((beyond, step, at))
        })
        .collect();
    free.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // Scattered loosely in a band rather than lined up along the edge.
    free.truncate(alone.len() * 3);
    free.sort_unstable_by_key(|(_, step, _)| mix(*step as u64));
    free.truncate(alone.len());
    free.sort_unstable_by_key(|(_, step, _)| *step);
    for (node, (_, _, [x, y])) in alone.iter().zip(free) {
        // Off the spread's own lines, which the eye would follow.
        let turn = (mix(graph.ids[*node as usize]) % 6_283) as f32 / 1_000.0;
        picture[*node as usize] = [
            x * WIDER.sqrt() + 5.0 * turn.cos(),
            y / WIDER.sqrt() + 5.0 * turn.sin(),
        ];
    }
    picture
}

/// How far from the middle the groups reach in each direction, smoothed,
/// in the field's own proportions.
fn edge(taken: &HashSet<(i32, i32)>) -> Vec<f32> {
    let mut edge = vec![0.0f32; SECTORS];
    for (x, y) in taken {
        let x = (*x as f32 + 0.5) * SQUARE / WIDER.sqrt();
        let y = (*y as f32 + 0.5) * SQUARE * WIDER.sqrt();
        let angle = y.atan2(x) + std::f32::consts::PI;
        let sector = (angle / std::f32::consts::TAU * SECTORS as f32) as usize % SECTORS;
        edge[sector] = edge[sector].max(x.hypot(y));
    }
    let spread = 5isize;
    (0..SECTORS as isize)
        .map(|sector| {
            let near = |step: isize| edge[(sector + step).rem_euclid(SECTORS as isize) as usize];
            let mean = (-spread..=spread).map(near).sum::<f32>() / (2 * spread + 1) as f32;
            near(0).max(mean)
        })
        .collect()
}
