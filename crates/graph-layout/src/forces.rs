//! One tick of the forces: every node pushes the others away, links pull
//! their ends to a length, a light pull keeps the group together, and
//! nodes never overlap. The heat falls each tick, so the picture settles.

use crate::{Point, mix, tree::Tree};

/// How strongly a node pushes, before its links add to it.
const CHARGE: f32 = 26.0;
/// How far a push reaches.
const REACH: f32 = 1_400.0;
/// How much of its speed a node keeps from tick to tick.
const KEEP: f32 = 0.6;
/// The clear space around each node.
const CLEAR: f32 = 5.0;

/// A link with its length and how firmly each end follows it.
#[derive(Clone, Copy)]
pub(crate) struct Spring {
    pub a: u32,
    pub b: u32,
    pub length: f32,
    pub pull_a: f32,
    pub pull_b: f32,
}

pub(crate) struct Forces {
    pub positions: Vec<Point>,
    velocities: Vec<Point>,
    charges: Vec<f32>,
    radii: Vec<f32>,
    springs: Vec<Spring>,
    gravity: f32,
    /// The nodes that move, or none when all do.
    moving: Option<Vec<bool>>,
    tree: Tree,
    grid: Grid,
}

impl Forces {
    /// `masses` says how many nodes each stands for: one, except at a
    /// coarse level of a large graph.
    pub fn new(
        positions: Vec<Point>,
        masses: &[f32],
        radii: &[f32],
        links: &[(u32, u32, f32)],
    ) -> Self {
        let count = positions.len();
        let mut degrees = vec![0.0f32; count];
        for (a, b, weight) in links {
            degrees[*a as usize] += weight;
            degrees[*b as usize] += weight;
        }
        let springs = links
            .iter()
            .map(|(a, b, weight)| {
                let (i, j) = (*a as usize, *b as usize);
                let (di, dj) = (degrees[i], degrees[j]);
                // A leaf stays close to its hub, and two hubs keep room
                // between them for what each gathers.
                let shared = di.min(dj) / weight;
                let length = radii[i] + radii[j] + 16.0 * (masses[i] + masses[j] - 1.0).sqrt()
                        + 14.0 * (shared - 1.0).clamp(0.0, 60.0).sqrt()
                        // Room for many leaves to stand around one hub.
                        + 3.2 * (di.max(dj) / weight - 1.0).clamp(0.0, 80.0).sqrt();
                let strength = (weight / di.min(dj)).clamp(0.02, 1.0);
                Spring {
                    a: *a,
                    b: *b,
                    length,
                    pull_a: strength * dj / (di + dj),
                    pull_b: strength * di / (di + dj),
                }
            })
            .collect();
        let charges = (0..count)
            .map(|node| CHARGE * (masses[node] + 0.45 * degrees[node].sqrt()))
            .collect();
        Self {
            velocities: vec![[0.0; 2]; count],
            charges,
            radii: radii.to_vec(),
            springs,
            gravity: 0.022,
            moving: None,
            tree: Tree::default(),
            grid: Grid::default(),
            positions,
        }
    }

    /// Hold every node still except those `moving` says, with no pull to
    /// the middle.
    pub fn only(mut self, moving: Vec<bool>) -> Self {
        self.moving = Some(moving);
        self.gravity = 0.0;
        self
    }

    /// Run `ticks` ticks while the heat falls from `from` to `to`.
    pub fn run(&mut self, ticks: u32, from: f32, to: f32) {
        let fall = (to / from).powf(1.0 / ticks.max(1) as f32);
        let mut heat = from;
        for _ in 0..ticks {
            self.tick(heat);
            heat *= fall;
        }
    }

    pub fn tick(&mut self, heat: f32) {
        for spring in &self.springs {
            let (i, j) = (spring.a as usize, spring.b as usize);
            let mut dx = self.positions[j][0] + self.velocities[j][0]
                - self.positions[i][0]
                - self.velocities[i][0];
            let mut dy = self.positions[j][1] + self.velocities[j][1]
                - self.positions[i][1]
                - self.velocities[i][1];
            let distance = (dx * dx + dy * dy).sqrt().max(0.01);
            // A link that spans two clusters pulls no harder than one
            // stretched a little, so each cluster keeps its own shape.
            let stretch = (distance - spring.length).min(spring.length * 1.6);
            let pull = stretch / distance * heat;
            dx *= pull;
            dy *= pull;
            self.velocities[i][0] += dx * spring.pull_a;
            self.velocities[i][1] += dy * spring.pull_a;
            self.velocities[j][0] -= dx * spring.pull_b;
            self.velocities[j][1] -= dy * spring.pull_b;
        }
        self.tree.build(&self.positions, &self.charges);
        for node in self.tree.bodies() {
            let node = node as usize;
            if self.moving.as_ref().is_some_and(|moving| !moving[node]) {
                continue;
            }
            let at = self.positions[node];
            let push = self.tree.push(at, REACH);
            let velocity = &mut self.velocities[node];
            velocity[0] += (push[0] - at[0] * self.gravity) * heat;
            velocity[1] += (push[1] - at[1] * self.gravity * 1.7) * heat;
        }
        self.grid
            .separate(&self.positions, &mut self.velocities, &self.radii);
        for node in 0..self.positions.len() {
            let velocity = &mut self.velocities[node];
            if self.moving.as_ref().is_some_and(|moving| !moving[node]) {
                *velocity = [0.0; 2];
                continue;
            }
            for (at, speed) in self.positions[node].iter_mut().zip(velocity) {
                *speed *= KEEP;
                *at += *speed;
            }
        }
    }
}

/// Finds the nodes that touch.
#[derive(Default)]
struct Grid {
    cells: Vec<(u64, u32)>,
}

impl Grid {
    /// Push apart the nodes that would overlap.
    fn separate(&mut self, positions: &[Point], velocities: &mut [Point], radii: &[f32]) {
        let widest = radii.iter().copied().fold(0.0, f32::max);
        let size = (widest + CLEAR) * 2.0;
        let key = |x: i32, y: i32| ((x as u32 as u64) << 32) | u64::from(y as u32);
        let cell = |point: Point| {
            (
                (point[0] / size).floor() as i32,
                (point[1] / size).floor() as i32,
            )
        };
        self.cells.clear();
        self.cells
            .extend(positions.iter().enumerate().map(|(node, point)| {
                let (x, y) = cell(*point);
                (key(x, y), node as u32)
            }));
        self.cells.sort_unstable();
        for index in 0..self.cells.len() {
            let (_, a) = self.cells[index];
            let i = a as usize;
            let (x, y) = cell(positions[i]);
            for (nx, ny) in [
                (x, y),
                (x, y + 1),
                (x + 1, y - 1),
                (x + 1, y),
                (x + 1, y + 1),
            ] {
                let wanted = key(nx, ny);
                let mut other = if (nx, ny) == (x, y) {
                    index + 1
                } else {
                    self.cells.partition_point(|(cell, _)| *cell < wanted)
                };
                while let Some((_, b)) = self.cells.get(other).filter(|(cell, _)| *cell == wanted) {
                    let j = *b as usize;
                    let mut dx =
                        positions[i][0] + velocities[i][0] - positions[j][0] - velocities[j][0];
                    let mut dy =
                        positions[i][1] + velocities[i][1] - positions[j][1] - velocities[j][1];
                    let clear = radii[i] + radii[j] + CLEAR;
                    let mut distance2 = dx * dx + dy * dy;
                    if distance2 < clear * clear {
                        if distance2 < 0.000_1 {
                            let angle = (mix((i as u64) << 32 | j as u64) % 628) as f32 / 100.0;
                            (dx, dy) = (angle.cos() * 0.1, angle.sin() * 0.1);
                            distance2 = 0.01;
                        }
                        let distance = distance2.sqrt();
                        let push = (clear - distance) / distance * 0.7;
                        let share = radii[j] * radii[j]
                            / (radii[i] * radii[i] + radii[j] * radii[j]).max(0.01);
                        velocities[i][0] += dx * push * share;
                        velocities[i][1] += dy * push * share;
                        velocities[j][0] -= dx * push * (1.0 - share);
                        velocities[j][1] -= dy * push * (1.0 - share);
                    }
                    other += 1;
                }
            }
        }
    }
}
