//! Moving one node by hand. The nodes around it hang on springs from
//! where the layout put them, so they follow softly, those with fewer
//! other links the most, and nothing else in the picture moves.

use crate::{Neighbours, Point};

/// How many links away a node still follows.
const HOPS: usize = 3;
/// How many nodes follow at most.
const MOST: usize = 600;
/// How much of its neighbours' movement a node takes on.
const FOLLOW: f32 = 0.86;
/// The springs' response, in radians a second, critically damped.
const RESPONSE: f32 = 13.0;

struct Follower {
    node: u32,
    home: Point,
    /// How far from home it is, and how fast it moves.
    offset: Point,
    speed: Point,
    /// Its neighbours among the followers, by index.
    near: Vec<u32>,
    /// How many neighbours it has in all.
    links: f32,
}

/// A node held by the pointer, and the nodes that follow it.
pub struct Drag {
    /// The first is the one held.
    followers: Vec<Follower>,
}

impl Drag {
    /// Take hold of `node` in the picture `positions`.
    pub fn new(node: u32, positions: &[Point], near: &Neighbours) -> Self {
        let mut nodes = vec![node];
        let mut from = 0;
        for _ in 0..HOPS {
            let to = nodes.len();
            for index in from..to {
                for other in near.of(nodes[index]) {
                    if nodes.len() < MOST && !nodes.contains(other) {
                        nodes.push(*other);
                    }
                }
            }
            from = to;
        }
        let followers = nodes
            .iter()
            .map(|node| Follower {
                node: *node,
                home: positions[*node as usize],
                offset: [0.0; 2],
                speed: [0.0; 2],
                near: near
                    .of(*node)
                    .iter()
                    .filter_map(|other| nodes.iter().position(|known| known == other))
                    .map(|index| index as u32)
                    .collect(),
                links: near.of(*node).len() as f32,
            })
            .collect();
        Self { followers }
    }

    pub fn node(&self) -> u32 {
        self.followers[0].node
    }

    /// Move the held node to `to`, let the others follow for `seconds`,
    /// and write where they all are to `positions`. Returns whether any
    /// still moves.
    pub fn step(&mut self, to: Point, seconds: f32, positions: &mut [Point]) -> bool {
        let held = &mut self.followers[0];
        held.offset = [to[0] - held.home[0], to[1] - held.home[1]];
        let steps = (seconds / 0.008).ceil().clamp(1.0, 8.0);
        let dt = (seconds / steps).min(0.02);
        let mut fastest = 0.0f32;
        for _ in 0..steps as u32 {
            fastest = 0.0;
            for index in 1..self.followers.len() {
                let follower = &self.followers[index];
                let mut wanted = [0.0; 2];
                for other in &follower.near {
                    let other = self.followers[*other as usize].offset;
                    wanted[0] += other[0];
                    wanted[1] += other[1];
                }
                let share = FOLLOW / follower.links;
                let follower = &mut self.followers[index];
                for (axis, wanted) in wanted.iter().enumerate() {
                    let away = wanted * share - follower.offset[axis];
                    let speed = &mut follower.speed[axis];
                    *speed += (away * RESPONSE * RESPONSE - 2.0 * RESPONSE * *speed) * dt;
                    follower.offset[axis] += *speed * dt;
                    fastest = fastest.max(speed.abs());
                }
            }
        }
        for follower in &self.followers {
            positions[follower.node as usize] = [
                follower.home[0] + follower.offset[0],
                follower.home[1] + follower.offset[1],
            ];
        }
        fastest > 0.5
    }
}
