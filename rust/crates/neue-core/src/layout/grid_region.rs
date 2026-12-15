//! The outline of a set of grid cells, traced exactly on the integer lattice between them, ported from
//! `core/layout/GridRegion.kt`: cards that touch share an edge, the outline goes round the outside of the whole cluster,
//! and two cells meeting only at a corner are two rings.
//!
//! Which ring comes first, and the corner each starts at, is the order of Kotlin's `HashMap` of lattice points: the
//! point a `java.util.HashMap` iterates first. [`outline`] keeps that order (see `PointMap`).
//!
//! Parity lane: `grid`.

use std::collections::{HashMap, HashSet};

/// `GridPoint`: a point on the lattice between grid cells, in cell units. (0, 0) is the top-left corner of cell (0, 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridPoint {
    /// Across, to the right.
    pub x: i32,
    /// Down.
    pub y: i32,
}

/// `RegionRing`: one closed loop of a region's boundary, its corners in order, traced clockwise on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionRing {
    /// The corners.
    pub corners: Vec<GridPoint>,
}

impl RegionRing {
    /// `signedArea2`: twice the signed area, positive for an outer ring and negative for a hole, summed as Kotlin's
    /// `Int`s, wrapping.
    #[must_use]
    pub fn signed_area2(&self) -> i32 {
        let n = self.corners.len();
        (0..n).fold(0_i32, |sum, i| {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % n]);
            sum.wrapping_add(a.x.wrapping_mul(b.y).wrapping_sub(b.x.wrapping_mul(a.y)))
        })
    }

    /// `isHole`.
    #[must_use]
    pub fn is_hole(&self) -> bool {
        self.signed_area2() < 0
    }
}

/// A `java.util.HashMap<GridPoint, MutableList<GridPoint>>` as far as `outline` asks it: what each key holds, and
/// which key it iterates first.
///
/// A `GridPoint`'s hash is a data class's, `31 · x + y`, spread as `h ^ (h >>> 16)`; its bucket is that masked by the
/// table's size, which starts at 16 and doubles each time the keys pass three quarters of it, and never shrinks. The
/// map iterates bucket by bucket, and within a bucket in the order the keys arrived, which a doubling keeps. A bucket
/// of nine keys or more in a table of 64 or more becomes a tree, whose order is not modelled here; the layout's grids
/// are too small to make one.
struct PointMap {
    lists: HashMap<GridPoint, (u64, Vec<GridPoint>)>,
    arrived: u64,
    capacity: u32,
    size: u32,
}

impl PointMap {
    fn new() -> Self {
        PointMap { lists: HashMap::new(), arrived: 0, capacity: 16, size: 0 }
    }

    /// `getOrPut(from) { mutableListOf() }.add(to)`.
    fn add(&mut self, from: GridPoint, to: GridPoint) {
        if let Some((_, list)) = self.lists.get_mut(&from) {
            list.push(to);
            return;
        }
        self.lists.insert(from, (self.arrived, vec![to]));
        self.arrived += 1;
        self.size += 1;
        if self.size * 4 > self.capacity * 3 {
            self.capacity *= 2;
        }
    }

    fn bucket(&self, point: GridPoint) -> u32 {
        let hash = point.x.wrapping_mul(31).wrapping_add(point.y);
        let raw = u32::from_ne_bytes(hash.to_ne_bytes());
        (raw ^ (raw >> 16)) & (self.capacity - 1)
    }

    /// `keys.first()`.
    fn first(&self) -> Option<GridPoint> {
        self.lists.iter().min_by_key(|(point, (arrived, _))| (self.bucket(**point), *arrived)).map(|(point, _)| *point)
    }

    fn remove(&mut self, key: GridPoint) {
        if self.lists.remove(&key).is_some() {
            self.size -= 1;
        }
    }
}

/// `GridRegion.outline`: `cells` (indices into a `columns`-wide grid; a negative one is left out) traced into closed
/// rings, collinear points removed, diagonal touches separated.
#[must_use]
pub fn outline(cells: &[i32], columns: i32) -> Vec<RegionRing> {
    let width = columns.max(1);
    let mut occupied: Vec<(i32, i32)> = Vec::new();
    let mut seen = HashSet::new();
    for cell in cells.iter().filter(|cell| **cell >= 0) {
        let at = (cell / width, cell % width);
        if seen.insert(at) {
            occupied.push(at);
        }
    }
    if occupied.is_empty() {
        return Vec::new();
    }

    // Every edge of every cell whose neighbour is missing, directed so the inside of the region is on the right.
    let mut edges = PointMap::new();
    for &(row, col) in &occupied {
        let top_left = GridPoint { x: col, y: row };
        let top_right = GridPoint { x: col.wrapping_add(1), y: row };
        let bottom_right = GridPoint { x: col.wrapping_add(1), y: row.wrapping_add(1) };
        let bottom_left = GridPoint { x: col, y: row.wrapping_add(1) };
        if !seen.contains(&(row.wrapping_sub(1), col)) {
            edges.add(top_left, top_right);
        }
        if !seen.contains(&(row, col.wrapping_add(1))) {
            edges.add(top_right, bottom_right);
        }
        if !seen.contains(&(row.wrapping_add(1), col)) {
            edges.add(bottom_right, bottom_left);
        }
        if !seen.contains(&(row, col.wrapping_sub(1))) {
            edges.add(bottom_left, top_left);
        }
    }

    let mut rings = Vec::new();
    while let Some(start) = edges.first() {
        let mut next = take(&mut edges, start, 0);
        let mut current = start;
        let mut path = vec![start];
        while next != start {
            path.push(next);
            // A boundary that does not close is impossible for a union of cells; abandoning the ring is better than
            // looping for ever.
            let Some((_, outgoing)) = edges.lists.get(&next) else { break };
            // At a lattice point where four edges meet, the turn that keeps the inside on the right.
            let chosen = if outgoing.len() == 1 { 0 } else { pick_turn(current, next, outgoing) };
            let following = take(&mut edges, next, chosen);
            current = next;
            next = following;
        }
        if path.len() >= 4 {
            rings.push(RegionRing { corners: drop_collinear(&path) });
        }
    }
    rings
}

/// `edges.getValue(key).removeAt(at)`, and the key removed when its list is empty.
fn take(edges: &mut PointMap, key: GridPoint, at: usize) -> GridPoint {
    let Some((_, list)) = edges.lists.get_mut(&key) else { return key };
    let taken = list.remove(at);
    if list.is_empty() {
        edges.remove(key);
    }
    taken
}

/// `GridRegion.isConnected`: whether the cells (the negative ones left out) are one shape, edge to edge.
#[must_use]
pub fn is_connected(cells: &[i32], columns: i32) -> bool {
    let width = columns.max(1);
    let kept: Vec<i32> = cells.iter().copied().filter(|cell| *cell >= 0).collect();
    let mut remaining: HashSet<i32> = kept.iter().copied().collect();
    if remaining.len() <= 1 {
        return true;
    }
    let first = kept[0];
    remaining.remove(&first);
    let mut frontier = std::collections::VecDeque::from([first]);
    while let Some(cell) = frontier.pop_front() {
        let (row, col) = (cell / width, cell % width);
        let neighbours = [
            (row > 0).then(|| cell.wrapping_sub(width)),
            Some(cell.wrapping_add(width)),
            (col > 0).then(|| cell.wrapping_sub(1)),
            (col < width - 1).then(|| cell.wrapping_add(1)),
        ];
        for neighbour in neighbours.into_iter().flatten() {
            if remaining.remove(&neighbour) {
                frontier.push_back(neighbour);
            }
        }
    }
    remaining.is_empty()
}

/// At a four-way lattice point, the outgoing edge that turns right hardest: the first of the clockwise ones, else
/// straight on, else anticlockwise.
fn pick_turn(from: GridPoint, at: GridPoint, options: &[GridPoint]) -> usize {
    let (in_x, in_y) = (at.x.wrapping_sub(from.x), at.y.wrapping_sub(from.y));
    let rank = |to: GridPoint| {
        let (out_x, out_y) = (to.x.wrapping_sub(at.x), to.y.wrapping_sub(at.y));
        let cross = in_x.wrapping_mul(out_y).wrapping_sub(in_y.wrapping_mul(out_x));
        match cross {
            1.. => 0,
            0 => 1,
            _ => 2,
        }
    };
    let mut best = 0;
    for (index, option) in options.iter().enumerate() {
        if rank(*option) < rank(options[best]) {
            best = index;
        }
    }
    best
}

/// Corners only: a point with the same direction in and out is not one.
fn drop_collinear(path: &[GridPoint]) -> Vec<GridPoint> {
    if path.len() < 3 {
        return path.to_vec();
    }
    let n = path.len();
    (0..n)
        .filter(|&i| {
            let (previous, point, next) = (path[(i + n - 1) % n], path[i], path[(i + 1) % n]);
            let (in_x, in_y) = (point.x.wrapping_sub(previous.x), point.y.wrapping_sub(previous.y));
            let (out_x, out_y) = (next.x.wrapping_sub(point.x), next.y.wrapping_sub(point.y));
            in_x.wrapping_mul(out_y).wrapping_sub(in_y.wrapping_mul(out_x)) != 0
        })
        .map(|i| path[i])
        .collect()
}
