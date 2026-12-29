//! A Barnes-Hut tree: far nodes push as one, so a tick costs about
//! n log n. It sorts the bodies along a Z-order curve and lays the cells
//! out depth first, each with the cell to skip to, so a walk reads memory
//! forward and needs no stack.

use crate::Point;

const LEAF: usize = 8;
const DEPTH: u32 = 16;

struct Cell {
    center: Point,
    charge: f32,
    /// The square of the cell's width.
    width2: f32,
    /// The bodies of a leaf, or an empty range.
    from: u32,
    to: u32,
    /// The next cell once this one is done.
    skip: u32,
}

#[derive(Default)]
pub(crate) struct Tree {
    order: Vec<(u32, u32)>,
    xs: Vec<f32>,
    ys: Vec<f32>,
    charges: Vec<f32>,
    cells: Vec<Cell>,
}

/// Spread the low 16 bits of `value` over the even bits.
fn spread(value: u32) -> u32 {
    let mut value = value & 0xffff;
    value = (value | (value << 8)) & 0x00ff_00ff;
    value = (value | (value << 4)) & 0x0f0f_0f0f;
    value = (value | (value << 2)) & 0x3333_3333;
    (value | (value << 1)) & 0x5555_5555
}

impl Tree {
    pub fn build(&mut self, positions: &[Point], charges: &[f32]) {
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for point in positions {
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        let width = (max[0] - min[0]).max(max[1] - min[1]).max(1.0);
        let scale = 65_535.0 / width;
        self.order.clear();
        self.order
            .extend(positions.iter().enumerate().map(|(index, point)| {
                let x = ((point[0] - min[0]) * scale) as u32;
                let y = ((point[1] - min[1]) * scale) as u32;
                (spread(x) | (spread(y) << 1), index as u32)
            }));
        self.order.sort_unstable();
        self.xs.clear();
        self.ys.clear();
        self.charges.clear();
        for (_, index) in &self.order {
            let index = *index as usize;
            self.xs.push(positions[index][0]);
            self.ys.push(positions[index][1]);
            self.charges.push(charges[index]);
        }
        self.cells.clear();
        if !positions.is_empty() {
            self.cell(0, positions.len(), 0, width);
        }
    }

    fn cell(&mut self, from: usize, to: usize, depth: u32, width: f32) {
        let at = self.cells.len();
        let (mut x, mut y, mut charge) = (0.0, 0.0, 0.0);
        for body in from..to {
            let weight = self.charges[body];
            x += self.xs[body] * weight;
            y += self.ys[body] * weight;
            charge += weight;
        }
        let leaf = to - from <= LEAF || depth == DEPTH;
        self.cells.push(Cell {
            center: [x / charge, y / charge],
            charge,
            width2: width * width,
            from: if leaf { from as u32 } else { 0 },
            to: if leaf { to as u32 } else { 0 },
            skip: 0,
        });
        if !leaf {
            let shift = 30 - 2 * depth;
            let mut start = from;
            for quarter in 0..4u32 {
                let end = start
                    + self.order[start..to]
                        .partition_point(|(code, _)| (code >> shift) & 3 <= quarter);
                if end > start {
                    self.cell(start, end, depth + 1, width / 2.0);
                }
                start = end;
            }
        }
        self.cells[at].skip = self.cells.len() as u32;
    }

    /// The nodes in the order the tree keeps them, near ones together.
    pub fn bodies(&self) -> impl Iterator<Item = u32> + '_ {
        self.order.iter().map(|(_, index)| *index)
    }

    /// The push on a body at `at` from every other, falling with the
    /// distance and gone past `reach`.
    pub fn push(&self, at: Point, reach: f32) -> Point {
        // Cells narrower than 0.9 of their distance push as one.
        const THETA2: f32 = 0.81;
        let reach2 = reach * reach;
        let (mut fx, mut fy) = (0.0, 0.0);
        let mut next = 0;
        while let Some(cell) = self.cells.get(next) {
            let dx = at[0] - cell.center[0];
            let dy = at[1] - cell.center[1];
            let distance2 = dx * dx + dy * dy;
            if cell.width2 < THETA2 * distance2 {
                if distance2 < reach2 {
                    let push = cell.charge / distance2;
                    fx += dx * push;
                    fy += dy * push;
                }
                next = cell.skip as usize;
            } else if cell.to > cell.from {
                for body in cell.from as usize..cell.to as usize {
                    let dx = at[0] - self.xs[body];
                    let dy = at[1] - self.ys[body];
                    // The body itself is no distance away, so it adds
                    // nothing.
                    let distance2 = (dx * dx + dy * dy).max(16.0);
                    let push = self.charges[body] / distance2;
                    fx += dx * push;
                    fy += dy * push;
                }
                next = cell.skip as usize;
            } else {
                next += 1;
            }
        }
        [fx, fy]
    }
}
