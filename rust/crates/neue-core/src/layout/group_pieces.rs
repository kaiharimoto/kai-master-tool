//! The deck broken into pieces by its groups, ported from `core/layout/GroupPieces.kt`: cards of one group that touch
//! are a piece, flush inside, and each piece is shifted right and down by whole gaps so there is a gap between any two.
//!
//! Pieces are grown, not found: every run along a row is a piece to begin with, and a run joins the run of its group
//! above it unless that would put a piece on both sides of another (the U of ungrouped cards round a grouped one),
//! which no shift can satisfy. The last row's runs may slide along it to stand under their own groups
//! ([`straggler_columns`]).
//!
//! Parity lane: `group-pieces`.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::layout::{Thrown, float, min};

/// `PieceLayout`: where each position of the deck stands, which piece it is in, and how many gaps its piece is moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceLayout {
    /// The grid's width, in cards.
    pub columns: i32,
    /// Which piece each position is in: an index into the pieces, in reading order.
    pub piece: Vec<i32>,
    /// How many gaps right each position's piece is moved.
    pub shift_x: Vec<i32>,
    /// How many gaps down.
    pub shift_y: Vec<i32>,
    /// The column each position stands in.
    pub column: Vec<i32>,
    /// The row each position stands in, where it is not its index's (Fitted's and Separate's bands).
    pub row_of: Option<Vec<i32>>,
}

/// `LabelEdge`: a group's name tab, over `cells` cards along one row from position `first`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LabelEdge {
    /// The position the tab starts over.
    pub first: i32,
    /// How many cards it spans.
    pub cells: i32,
}

/// An index of a Kotlin list, as a `usize`; a negative one is past every list.
fn at_index(p: i32) -> usize {
    usize::try_from(p).unwrap_or(usize::MAX)
}

/// A list's position as Kotlin's `Int`.
fn position(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(i32::MAX)
}

impl PieceLayout {
    /// `PieceLayout(columns, piece, shiftX, shiftY)`: every position in its index's column, rows read off the index.
    #[must_use]
    pub fn new(columns: i32, piece: Vec<i32>, shift_x: Vec<i32>, shift_y: Vec<i32>) -> Self {
        let width = columns.max(1);
        let column = (0..piece.len()).map(|i| position(i) % width).collect();
        PieceLayout { columns, piece, shift_x, shift_y, column, row_of: None }
    }

    /// `col(p)`: position `p`'s column, its index's past the list.
    #[must_use]
    pub fn col(&self, p: i32) -> i32 {
        match self.column.get(at_index(p)) {
            Some(c) => *c,
            // Kotlin's `p % columns`; no layout has no columns.
            None => {
                if self.columns == 0 {
                    0
                } else {
                    p.wrapping_rem(self.columns)
                }
            }
        }
    }

    /// `row(p)`: position `p`'s row, its index's unless [`PieceLayout::row_of`] says otherwise.
    #[must_use]
    pub fn row(&self, p: i32) -> i32 {
        match self.row_of.as_ref().and_then(|rows| rows.get(at_index(p))) {
            Some(r) => *r,
            None => {
                if self.columns == 0 {
                    0
                } else {
                    p.wrapping_div(self.columns)
                }
            }
        }
    }

    /// `rowCount`: how many rows the positions take.
    #[must_use]
    pub fn row_count(&self) -> i32 {
        (0..self.piece.len()).map(|p| self.row(position(p))).max().map_or(0, |last| last.wrapping_add(1))
    }

    /// `at(row, col)`: the position standing in that cell, or `None` for an empty cell or one off the grid. Kotlin keys
    /// its cells by `row · columns + col`, the last position of a key standing there.
    #[must_use]
    pub fn at(&self, row: i32, col: i32) -> Option<i32> {
        if !(0..self.columns).contains(&col) || row < 0 {
            return None;
        }
        let key = row.wrapping_mul(self.columns).wrapping_add(col);
        (0..self.piece.len())
            .rev()
            .map(position)
            .find(|&p| self.row(p).wrapping_mul(self.columns).wrapping_add(self.col(p)) == key)
    }

    /// `spanX`: the most gaps any row gained.
    #[must_use]
    pub fn span_x(&self) -> i32 {
        self.shift_x.iter().copied().max().unwrap_or(0)
    }

    /// `spanY`: the most gaps any column gained.
    #[must_use]
    pub fn span_y(&self) -> i32 {
        self.shift_y.iter().copied().max().unwrap_or(0)
    }

    /// `pieces`: how many pieces there are.
    #[must_use]
    pub fn pieces(&self) -> i32 {
        self.piece.iter().copied().max().unwrap_or(-1).wrapping_add(1)
    }

    /// `outerSides(p)`: which of card `p`'s sides, left, top, right and bottom, face outside its piece or the grid.
    /// Kotlin throws where `p` is no position and a neighbour is there to compare it with.
    pub fn outer_sides(&self, p: i32) -> Result<[bool; 4], Thrown> {
        let (r, c) = (self.row(p), self.col(p));
        let other = |q: Option<i32>| -> Result<bool, Thrown> {
            let Some(q) = q else { return Ok(true) };
            let mine = self.piece.get(at_index(p)).ok_or(Thrown::IndexOutOfBounds)?;
            Ok(self.piece[at_index(q)] != *mine)
        };
        Ok([
            other(self.at(r, c.wrapping_sub(1)))?,
            other(self.at(r.wrapping_sub(1), c))?,
            other(self.at(r, c.wrapping_add(1)))?,
            other(self.at(r.wrapping_add(1), c))?,
        ])
    }

    /// `labelEdge(keys, key, need)`: where `key`'s name is written, on the longest stretch of a piece's top edge with
    /// nothing of its own piece above it, a stretch the name fits (`need`, in card widths) being as long as any; then
    /// the larger piece, then reading order. `None` when `keys` is not one a position.
    #[must_use]
    pub fn label_edge(&self, keys: &[Option<String>], key: &str, need: f32) -> Option<LabelEdge> {
        if keys.len() != self.piece.len() {
            return None;
        }
        let mut sizes: HashMap<i32, i32> = HashMap::new();
        for (p, k) in keys.iter().enumerate() {
            if k.as_deref() == Some(key) {
                *sizes.entry(self.piece[p]).or_insert(0) += 1;
            }
        }
        let piece_of = |p: i32| self.piece[at_index(p)];
        let top = |p: i32| keys[at_index(p)].as_deref() == Some(key) && self.outer_sides(p).is_ok_and(|sides| sides[1]);
        let mut best = None;
        let mut best_score = -1.0_f32;
        let mut best_size = -1;
        for p in (0..keys.len()).map(position) {
            let left = self.at(self.row(p), self.col(p).wrapping_sub(1));
            if !top(p) || left.is_some_and(|left| top(left) && piece_of(left) == piece_of(p)) {
                continue;
            }
            let mut run = 1;
            while let Some(next) = self.at(self.row(p), self.col(p).wrapping_add(run)) {
                if !top(next) || piece_of(next) != piece_of(p) {
                    break;
                }
                run += 1;
            }
            let score = min(float(run), need);
            let size = sizes.get(&piece_of(p)).copied().unwrap_or(0);
            if score > best_score + 1e-4 || (score > best_score - 1e-4 && size > best_size) {
                best = Some(LabelEdge { first: p, cells: run });
                best_score = score;
                best_size = size;
            }
        }
        best
    }
}

/// `PieceLayout.EMPTY`.
#[must_use]
pub fn empty() -> PieceLayout {
    PieceLayout::new(1, Vec::new(), Vec::new(), Vec::new())
}

/// `StragglerSlide.columns`: the column each position stands in. A short last row's runs, each group's cards kept
/// together and in order, are placed along it where most of them stand under a card of their own group; the row stays
/// as read when nothing gains, and among placements that gain as much the one nearest the row as read wins.
#[must_use]
pub fn straggler_columns(keys: &[Option<String>], columns: i32) -> Vec<i32> {
    let n = position(keys.len());
    let width = columns.max(1);
    let mut col: Vec<i32> = (0..n).map(|i| i % width).collect();
    if columns <= 1 {
        return col;
    }
    let first = (n / columns) * columns;
    if n % columns == 0 || first == 0 {
        return col;
    }
    // The last row's runs, in order: start position, length, group.
    let mut runs: Vec<(i32, i32, &Option<String>)> = Vec::new();
    let mut p = first;
    while p < n {
        let mut q = p;
        while q + 1 < n && keys[at_index(q + 1)] == keys[at_index(p)] {
            q += 1;
        }
        runs.push((p, q - p + 1, &keys[at_index(p)]));
        p = q + 1;
    }
    let above = first - columns;
    let score = |run: &(i32, i32, &Option<String>), start: i32| -> i32 {
        (0..run.1).map(|it| i32::from(keys[at_index(above + start + it)] == *run.2)).sum()
    };
    let mut tail = vec![0; runs.len() + 1];
    for i in (0..runs.len()).rev() {
        tail[i] = tail[i + 1] + runs[i].1;
    }
    let mut slide = Slide { runs: &runs, tail: &tail, columns, first, memo: HashMap::new(), choice: HashMap::new() };
    let as_read: i32 = runs.iter().map(|run| score(run, run.0 - first)).sum();
    if slide.best(0, 0, &score).0 <= as_read {
        return col;
    }
    let mut from = 0;
    for (i, run) in runs.iter().enumerate() {
        let start = slide.choice[&(i64::try_from(i).unwrap_or_default() * 1024 + i64::from(from))];
        for k in 0..run.1 {
            col[at_index(run.0 + k)] = start + k;
        }
        from = start + run.1;
    }
    col
}

/// A last row's run (its start, its length and its group) and how many of its cards stand under their own group from
/// a column on.
type Run<'a> = (i32, i32, &'a Option<String>);
type Score<'a> = &'a dyn Fn(&Run<'_>, i32) -> i32;

/// The search over a last row's placements: the best of runs `i..` with run `i` starting at or after `from`, by score
/// and then by least moved, remembered under Kotlin's key `i · 1024 + from`.
struct Slide<'a> {
    runs: &'a [(i32, i32, &'a Option<String>)],
    tail: &'a [i32],
    columns: i32,
    first: i32,
    memo: HashMap<i64, (i32, i32)>,
    choice: HashMap<i64, i32>,
}

impl Slide<'_> {
    fn best(&mut self, i: usize, from: i32, score: Score<'_>) -> (i32, i32) {
        if i == self.runs.len() {
            return (0, 0);
        }
        let key = i64::try_from(i).unwrap_or_default() * 1024 + i64::from(from);
        if let Some(found) = self.memo.get(&key) {
            return *found;
        }
        let run = self.runs[i];
        let mut top = (i32::MIN, i32::MIN);
        let mut at = from;
        for start in from..=(self.columns - self.tail[i]) {
            let rest = self.best(i + 1, start + run.1, score);
            let moved = start.wrapping_sub(run.0 - self.first).wrapping_abs();
            let here = (score(&run, start).wrapping_add(rest.0), rest.1.wrapping_sub(moved));
            if here.0 > top.0 || (here.0 == top.0 && here.1 > top.1) {
                top = here;
                at = start;
            }
        }
        self.memo.insert(key, top);
        self.choice.insert(key, at);
        top
    }
}

/// Where each position stands for [`of`]: its row by its index, its column by `col`, and who stands beside it.
struct Grid {
    columns: i32,
    col: Vec<i32>,
    cells: HashMap<i32, i32>,
}

impl Grid {
    fn new(columns: i32, col: Vec<i32>) -> Self {
        let cells = col.iter().enumerate().map(|(i, c)| ((position(i) / columns) * columns + c, position(i))).collect();
        Grid { columns, col, cells }
    }

    fn at(&self, row: i32, c: i32) -> Option<i32> {
        if (0..self.columns).contains(&c) { self.cells.get(&(row * self.columns + c)).copied() } else { None }
    }

    fn right(&self, p: i32) -> Option<i32> {
        self.at(p / self.columns, self.col[at_index(p)] + 1)
    }

    fn left(&self, p: i32) -> Option<i32> {
        self.at(p / self.columns, self.col[at_index(p)] - 1)
    }

    fn below(&self, p: i32) -> Option<i32> {
        self.at(p / self.columns + 1, self.col[at_index(p)])
    }
}

/// `GroupPieces.of`: the pieces of positions keyed `keys` (a group, or `None` for none), read in rows of `columns`.
#[must_use]
pub fn of(keys: &[Option<String>], columns: i32) -> PieceLayout {
    if keys.is_empty() || columns <= 0 {
        return PieceLayout::new(columns.max(1), Vec::new(), Vec::new(), Vec::new());
    }
    let n = keys.len();
    let grid = Grid::new(columns, straggler_columns(keys, columns));
    // Runs one row long, which can always be ordered, joined to the run above where they share a group, unless the
    // join makes a piece both sides of another; in reading order, so the top of the deck is kept whole first.
    let mut parent = row_runs(keys, &grid);
    let find = |parent: &[usize], x: usize| {
        let mut r = x;
        while parent[r] != r {
            r = parent[r];
        }
        r
    };
    for p in 0..n {
        let Some(q) = grid.below(position(p)) else { continue };
        let q = at_index(q);
        if keys[p] != keys[q] {
            continue;
        }
        let (a, b) = (find(&parent, p), find(&parent, q));
        if a == b {
            continue;
        }
        let (low, high) = (a.min(b), a.max(b));
        parent[high] = low;
        let roots: Vec<usize> = (0..n).map(|it| find(&parent, it)).collect();
        if solve(&grid, &roots).is_none() {
            parent[high] = high;
        }
    }
    let roots: Vec<usize> = (0..n).map(|it| find(&parent, it)).collect();
    solve(&grid, &number(&roots)).unwrap_or_else(|| PieceLayout {
        columns,
        piece: vec![0; n],
        shift_x: vec![0; n],
        shift_y: vec![0; n],
        column: grid.col.clone(),
        row_of: None,
    })
}

/// Every cell pointing at the first cell of its run along its row: the pieces nothing can stop.
fn row_runs(keys: &[Option<String>], grid: &Grid) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..keys.len()).collect();
    for p in 0..keys.len() {
        let Some(left) = grid.left(position(p)) else { continue };
        let left = at_index(left);
        if keys[p] == keys[left] {
            parent[p] = parent[left];
        }
    }
    parent
}

/// Roots renumbered 0, 1, 2… in the order they are first met.
fn number(roots: &[usize]) -> Vec<usize> {
    let mut seen: HashMap<usize, usize> = HashMap::new();
    roots
        .iter()
        .map(|root| {
            let next = seen.len();
            *seen.entry(*root).or_insert(next)
        })
        .collect()
}

fn solve(grid: &Grid, roots: &[usize]) -> Option<PieceLayout> {
    let piece = number(roots);
    let count = piece.iter().copied().max().map_or(0, |m| m + 1);
    let mut right = vec![HashSet::new(); count];
    let mut down = vec![HashSet::new(); count];
    for p in 0..piece.len() {
        if let Some(q) = grid.right(position(p)).map(at_index)
            && piece[q] != piece[p]
        {
            right[piece[p]].insert(piece[q]);
        }
        if let Some(q) = grid.below(position(p)).map(at_index)
            && piece[q] != piece[p]
        {
            down[piece[p]].insert(piece[q]);
        }
    }
    let x = longest(&right)?;
    let y = longest(&down)?;
    Some(PieceLayout {
        columns: grid.columns,
        piece: piece.iter().map(|it| position(*it)).collect(),
        shift_x: piece.iter().map(|it| x[*it]).collect(),
        shift_y: piece.iter().map(|it| y[*it]).collect(),
        column: grid.col.clone(),
        row_of: None,
    })
}

/// The longest path to every node of a graph, or `None` when it loops.
fn longest(edges: &[HashSet<usize>]) -> Option<Vec<i32>> {
    let count = edges.len();
    let mut incoming = vec![0; count];
    for out in edges {
        for b in out {
            incoming[*b] += 1;
        }
    }
    let mut ready: VecDeque<usize> = (0..count).filter(|it| incoming[*it] == 0).collect();
    let mut depth = vec![0; count];
    let mut done = 0;
    while let Some(a) = ready.pop_front() {
        done += 1;
        for &b in &edges[a] {
            depth[b] = depth[b].max(depth[a] + 1);
            incoming[b] -= 1;
            if incoming[b] == 0 {
                ready.push_back(b);
            }
        }
    }
    (done == count).then_some(depth)
}
