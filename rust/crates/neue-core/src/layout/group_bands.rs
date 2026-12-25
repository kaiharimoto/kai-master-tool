//! Fitted, the main deck as bands of group blocks, ported from `core/layout/GroupBands.kt` with `BandLayout`,
//! `BandMemory` and `BandSolves`.
//!
//! A copy set is one strip, a group a block of at most [`MAX_ROWS`] rows about a glance wide, the cards in no group a
//! group of their own, last; the deck is bands of stacks of blocks, every width tried and the one with the fewest empty
//! cells, blocks that read best and the largest cards in the pane winning, but never cards much smaller than the plain
//! deck's (the nine-tenths rule); an edit keeps the shapes the deck already has ([`BandMemory`]) unless a change buys
//! something. Every cost is Kotlin's `Float`, summed in Kotlin's order, and every search visits in Kotlin's order, which
//! the block search's leaf limit makes part of the answer.
//!
//! Parity lane: `group-bands`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::RangeInclusive;
use std::rc::Rc;

use crate::layout::group_pieces::PieceLayout;
use crate::layout::{Thrown, compare, float, float_to_int, ln, max, min};

/// `GroupArrangement`: how the builder lays the main deck out while its groups are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroupArrangement {
    /// The deck's own order, broken into pieces where groups touch.
    AsIs,
    /// Bands of group blocks fitted together.
    Fitted,
    /// Each group on rows of its own.
    Separate,
}

impl GroupArrangement {
    /// `entries`, in Kotlin's declared order.
    pub const ENTRIES: &'static [GroupArrangement] =
        &[GroupArrangement::AsIs, GroupArrangement::Fitted, GroupArrangement::Separate];

    /// `name`: the value's Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            GroupArrangement::AsIs => "AS_IS",
            GroupArrangement::Fitted => "FITTED",
            GroupArrangement::Separate => "SEPARATE",
        }
    }
}

/// `BandBlock`: a group's block, its rectangle in cells and where it stands among the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandBlock {
    /// The group's key, or `None` for the cards in no group.
    pub key: Option<String>,
    /// Its top row.
    pub row: i32,
    /// Its left column.
    pub col: i32,
    /// Its width, in cards.
    pub width: i32,
    /// Its height, in cards.
    pub height: i32,
    /// Which band, from the top.
    pub band: i32,
    /// Which stack along its band, from the left.
    pub stack: i32,
    /// How many blocks stand above it in its stack.
    pub above: i32,
}

/// `BandLayout`: where every position of the deck stands, and the blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandLayout {
    /// The deck's width, in cards.
    pub columns: i32,
    /// Its height, in cards.
    pub rows: i32,
    /// Each position's row.
    pub row: Vec<i32>,
    /// Each position's column.
    pub col: Vec<i32>,
    /// Which block each position is in.
    pub block: Vec<i32>,
    /// The blocks.
    pub blocks: Vec<BandBlock>,
}

/// `BandLayout.UNGROUPED`: the key the cards in no group are remembered by.
pub const UNGROUPED: &str = "\u{0}ungrouped";

impl BandLayout {
    /// `memory`: the shapes to prefer next time, so an edit does not reshuffle the deck.
    #[must_use]
    pub fn memory(&self) -> BandMemory {
        let mut shapes: Vec<(String, (i32, i32))> = Vec::new();
        for block in &self.blocks {
            let key = block.key.clone().unwrap_or_else(|| UNGROUPED.to_string());
            put(&mut shapes, key, (block.width, block.height));
        }
        BandMemory { columns: self.columns, shapes }
    }

    /// `setOrder(ids)`: the cards as the bands read, block by block in reading order and each block's cells row by row,
    /// each once. `ids` is each position's card; Kotlin throws where it is longer than the layout.
    pub fn set_order(&self, ids: &[i32]) -> Result<Vec<i32>, Thrown> {
        let mut reading: Vec<usize> = (0..self.blocks.len()).collect();
        reading.sort_by_key(|&b| (self.blocks[b].band, self.blocks[b].stack, self.blocks[b].above));
        let mut rank = vec![0; self.blocks.len()];
        for (i, b) in reading.iter().enumerate() {
            rank[*b] = i;
        }
        if ids.len() > self.block.len() && ids.len() > 1 {
            return Err(Thrown::IndexOutOfBounds);
        }
        let mut positions: Vec<usize> = (0..ids.len()).collect();
        let place = |p: usize| (rank[usize::try_from(self.block[p]).unwrap_or_default()], self.row[p], self.col[p]);
        if ids.len() > 1 {
            positions.sort_by_key(|&p| place(p));
        }
        let mut seen = HashSet::new();
        Ok(positions.into_iter().map(|p| ids[p]).filter(|id| seen.insert(*id)).collect())
    }

    /// `pieces()`: as the builder's pieces, one piece a block, each [`BandBlock::stack`] gaps right and
    /// [`BandBlock::band`] plus [`BandBlock::above`] gaps down, every card in its own row and column.
    #[must_use]
    pub fn pieces(&self) -> PieceLayout {
        let block = |b: &i32| &self.blocks[usize::try_from(*b).unwrap_or_default()];
        PieceLayout {
            columns: self.columns,
            piece: self.block.clone(),
            shift_x: self.block.iter().map(|b| block(b).stack).collect(),
            shift_y: self.block.iter().map(|b| block(b).band.wrapping_add(block(b).above)).collect(),
            column: self.col.clone(),
            row_of: Some(self.row.clone()),
        }
    }
}

/// `put` on a `LinkedHashMap`: a new key last, a known one's value replaced where it stands.
fn put(shapes: &mut Vec<(String, (i32, i32))>, key: String, shape: (i32, i32)) {
    match shapes.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = shape,
        None => shapes.push((key, shape)),
    }
}

/// `BandMemory`: what a deck looked like last, its width and each group's block by key, in the order the blocks were
/// read. Two memories are equal as Kotlin's maps are, whatever the order.
#[derive(Debug, Clone, Eq)]
pub struct BandMemory {
    /// The deck's width, in cards.
    pub columns: i32,
    /// Each group's block, width and height, by key ([`UNGROUPED`] for the cards in no group).
    pub shapes: Vec<(String, (i32, i32))>,
}

impl BandMemory {
    /// `shapes[key]`.
    #[must_use]
    pub fn shape(&self, key: &str) -> Option<(i32, i32)> {
        self.shapes.iter().find(|(k, _)| k == key).map(|(_, shape)| *shape)
    }
}

impl PartialEq for BandMemory {
    fn eq(&self, other: &Self) -> bool {
        self.columns == other.columns
            && self.shapes.len() == other.shapes.len()
            && self.shapes.iter().all(|(key, shape)| other.shape(key) == Some(*shape))
    }
}

/// What a deck's solutions are worked out from: the pane, the other rows and the gaps only weigh them.
#[derive(Debug, Clone, PartialEq)]
struct SolvedFrom {
    ids: Vec<i32>,
    keys: Vec<Option<String>>,
    order: Vec<String>,
    set_order: Vec<i32>,
    memory: Option<BandMemory>,
}

/// `BandSolves`: a deck's bands as solved at each width, kept from one [`layout`] to the next, so a pinch on the gaps or
/// a resized window weighs the same solutions again. Kept for one deck at a time.
#[derive(Default)]
pub struct BandSolves {
    from: Option<SolvedFrom>,
    by_width: HashMap<i32, Option<Rc<Solved>>>,
    packs: Option<PackMemo>,
}

/// `GroupBands.MAX_ROWS`: the tallest a block may be.
pub const MAX_ROWS: i32 = 4;
/// `GroupBands.GLANCE`: about how wide a block is read at a glance.
pub const GLANCE: i32 = 5;
const MOVE: f32 = 1.5;
const KEEP: f32 = 3.0;
const KEEP_WIDTH: f32 = 8.0;
const SCALE: f32 = 30.0;
const MIN_WIDTH: i32 = 6;
const MAX_WIDTH: i32 = 17;
/// The share of the plain deck's card below which a layout pays [`SHORT`] for every unit of log it falls short.
const AS_IS_SHARE: f32 = 0.9;
const SHORT: f32 = 300.0;
/// How many cards across the extra and side decks' rows are.
const OTHER_COLUMNS: f32 = 15.0;
/// The plain deck the fitted one is held to: ten across, sized for forty from the start.
const PLAIN_COLUMNS: i32 = 10;
const PLAIN_BASELINE: i32 = 40;
const LEAF_LIMIT: i32 = 5000;

/// What [`layout`] lays out: Kotlin's parameters of `GroupBands.layout`, with its defaults ([`BandInput::new`]).
#[derive(Debug, Clone)]
pub struct BandInput<'a> {
    /// Each position's card, by passcode.
    pub ids: &'a [i32],
    /// Each position's group, or `None`.
    pub keys: &'a [Option<String>],
    /// The groups' order; keys not in it follow in the order first met.
    pub order: &'a [String],
    /// The room the deck has, width by height, in any unit.
    pub pane: (f32, f32),
    /// The rows of other sections below it, fifteen across at the deck's width.
    pub other_rows: i32,
    /// A card's height over its width.
    pub card_aspect: f32,
    /// What the deck looked like last.
    pub memory: Option<&'a BandMemory>,
    /// The widths to try; `None` for six to seventeen, as the deck allows.
    pub widths: Option<RangeInclusive<i32>>,
    /// The room between two stacks across, in the pane's unit.
    pub gap_x: f32,
    /// The room between two bands, or two blocks of a stack, down.
    pub gap_y: f32,
    /// The Fitted order: a group's copy sets in this order, any not in it after, as the deck reads.
    pub set_order: &'a [i32],
}

impl<'a> BandInput<'a> {
    /// The deck, keys, order and pane, and Kotlin's defaults for the rest: no other rows, a card 86 by 59, no memory,
    /// every width, no gaps and no Fitted order.
    #[must_use]
    pub fn new(ids: &'a [i32], keys: &'a [Option<String>], order: &'a [String], pane: (f32, f32)) -> Self {
        BandInput {
            ids,
            keys,
            order,
            pane,
            other_rows: 0,
            card_aspect: 86.0 / 59.0,
            memory: None,
            widths: None,
            gap_x: 0.0,
            gap_y: 0.0,
            set_order: &[],
        }
    }
}

/// `GroupBands.layout`: the bands for the deck, or `None` when there is nothing to lay out. `solves` keeps the deck's
/// solutions for the next layout of the same deck.
#[must_use]
pub fn layout(input: &BandInput<'_>, solves: Option<&mut BandSolves>) -> Option<BandLayout> {
    solve_layout(input, solves, true)
}

/// `GroupBands.solveLayout`: [`layout`], every block packed afresh when `pack_memo` is false.
pub(crate) fn solve_layout(
    input: &BandInput<'_>,
    mut solves: Option<&mut BandSolves>,
    pack_memo: bool,
) -> Option<BandLayout> {
    let ids = input.ids;
    if ids.is_empty() || ids.len() != input.keys.len() {
        return None;
    }
    let groups = Rc::new(groups_of(ids, input.keys, input.order, input.set_order));
    let n = i32::try_from(ids.len()).unwrap_or(i32::MAX);
    let solved_from = SolvedFrom {
        ids: ids.to_vec(),
        keys: input.keys.to_vec(),
        order: input.order.to_vec(),
        set_order: input.set_order.to_vec(),
        memory: input.memory.cloned(),
    };
    if let Some(kept) = solves.as_deref_mut()
        && kept.from.as_ref() != Some(&solved_from)
    {
        kept.from = Some(solved_from);
        kept.by_width.clear();
        kept.packs = Some(PackMemo::new(Rc::clone(&groups)));
    }
    let mut own = PackMemo::new(Rc::clone(&groups));
    let mut solve = |w: i32| -> Option<Rc<Solved>> {
        let fresh = |mut memo: Option<&mut PackMemo>| {
            let mut packs = |q: usize, width: i32| match memo {
                Some(ref mut memo) => memo.get(q, width),
                None => pack(&groups[q].sets, width, groups[q].fixed_order).map(Rc::new),
            };
            Solver::new(&groups, w, input.memory, &mut packs).solve().map(Rc::new)
        };
        match solves.as_deref_mut() {
            None => fresh(if pack_memo { Some(&mut own) } else { None }),
            Some(kept) => {
                if let Some(found) = kept.by_width.get(&w) {
                    return found.clone();
                }
                let packs = if pack_memo { kept.packs.as_mut() } else { None };
                let found = fresh(packs);
                kept.by_width.insert(w, found.clone());
                found
            }
        }
    };
    // No deck is laid out no cards wide: that never ended (B44).
    let given = input.widths.clone().map(|widths| (*widths.start()).max(1)..=*widths.end());
    let range = given.unwrap_or(MIN_WIDTH.min(n)..=MAX_WIDTH.min(n.max(1)));
    let (pane, gap_x, gap_y, aspect) = (input.pane, input.gap_x, input.gap_y, input.card_aspect);
    let other_rows = float(input.other_rows);
    // The card each shape leaves room for: across, the cards and the gaps between stacks; down, the rows, the gaps
    // between bands, and the other sections' rows at this width.
    let card = |w: i32, rows: f32, span_x: i32, span_y: i32| -> f32 {
        let across = (pane.0 - float(span_x) * gap_x) / float(w);
        let down = (pane.1 - float(span_y) * gap_y) / (rows * aspect + other_rows * aspect * float(w) / OTHER_COLUMNS);
        let card = min(across, down);
        if card < 1e-6 { 1e-6 } else { card }
    };
    // The plain deck's rows as a fraction, so the floor moves smoothly with the count.
    let plain_rows = float(n.max(PLAIN_BASELINE)) / float(PLAIN_COLUMNS);
    let mut candidates = Vec::new();
    for w in range {
        if let Some(solved) = solve(w) {
            let scale = card(w, float(solved.rows()), solved.span_x(), solved.span_y());
            candidates.push((solved, scale));
        }
    }
    let plain = card(PLAIN_COLUMNS, plain_rows, 0, 0);
    let floor = plain * AS_IS_SHARE;
    // With the extra and side decks drawn at the deck's width, the deck is held to the plain deck's width too.
    let wide_floor = if input.other_rows > 0 { float(PLAIN_COLUMNS) * plain * AS_IS_SHARE } else { 0.0 };
    let mut best: Option<(f32, Rc<Solved>)> = None;
    for (solved, scale) in candidates {
        let w = solved.width;
        let wide = float(w) * scale + float(solved.span_x()) * gap_x;
        let mut total = solved.cost - SCALE * ln(scale)
            + SHORT * max(0.0, ln(floor / scale))
            + SHORT * max(0.0, ln(wide_floor / wide));
        if input.memory.is_some_and(|memory| memory.columns != w) {
            total += KEEP_WIDTH;
        }
        if best.as_ref().is_none_or(|(least, _)| total < *least - 1e-4) {
            best = Some((total, solved));
        }
    }
    best.map(|(_, solved)| solved.to_layout(ids, &groups))
}

// ---- groups and copy sets ------------------------------------------------------

/// `GroupBands.Group`: a group of the deck, its key, its copy sets (card, copies) in order, and which positions hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Group {
    pub(crate) key: Option<String>,
    pub(crate) sets: Vec<(i32, i32)>,
    pub(crate) positions: Vec<usize>,
    pub(crate) fixed_order: bool,
}

impl Group {
    fn size(&self) -> i32 {
        i32::try_from(self.positions.len()).unwrap_or(i32::MAX)
    }
}

/// `GroupBands.groupsOf`: the named groups by `order` (later ones, and those not in it, by where they are first met),
/// then the cards in no group; each group's copy sets in the Fitted order where it names them, then as the deck reads.
pub(crate) fn groups_of(ids: &[i32], keys: &[Option<String>], order: &[String], set_order: &[i32]) -> Vec<Group> {
    // `associate`: a value given twice keeps its last place.
    let placed: HashMap<i32, usize> = set_order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let rank: HashMap<&str, usize> = order.iter().enumerate().map(|(i, key)| (key.as_str(), i)).collect();
    let mut by_key: Vec<(Option<String>, Vec<usize>)> = Vec::new();
    for (p, key) in keys.iter().enumerate() {
        match by_key.iter_mut().find(|(k, _)| k == key) {
            Some((_, positions)) => positions.push(p),
            None => by_key.push((key.clone(), vec![p])),
        }
    }
    let mut named: Vec<&(Option<String>, Vec<usize>)> = by_key.iter().filter(|(k, _)| k.is_some()).collect();
    named.sort_by_key(|(key, positions)| {
        (key.as_deref().and_then(|k| rank.get(k)).copied().unwrap_or(usize::MAX), positions[0])
    });
    let ungrouped = by_key.iter().filter(|(k, _)| k.is_none());
    named
        .into_iter()
        .chain(ungrouped)
        .map(|(key, positions)| {
            let mut counts: Vec<(i32, i32)> = Vec::new();
            for p in positions {
                match counts.iter_mut().find(|(card, _)| *card == ids[*p]) {
                    Some((_, count)) => *count += 1,
                    None => counts.push((ids[*p], 1)),
                }
            }
            // The Fitted order first, where it names a card; the rest as the deck reads, after.
            counts.sort_by_key(|(card, _)| placed.get(card).copied().unwrap_or(usize::MAX));
            let fixed_order = counts.iter().any(|(card, _)| placed.contains_key(card));
            Group { key: key.clone(), sets: counts, positions: positions.clone(), fixed_order }
        })
        .collect()
}

// ---- a group's block -------------------------------------------------------

/// `GroupBands.Block`: a block's width and height, its cells (row, column, card), its empty cells, whether they only
/// end its last line, and how many sets were moved up out of order to fill a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) cells: Vec<(i32, i32, i32)>,
    pub(crate) holes: i32,
    pub(crate) clean: bool,
    pub(crate) moves: i32,
}

/// A cell as the search keys it.
fn cell_key(r: i32, c: i32) -> i64 {
    i64::from(r) * 64 + i64::from(c)
}

/// The search of [`pack`]: what it has placed, and the best block it has finished.
///
/// Kotlin hands each step the sets still to place, as the list less the one just placed; that is always the sets in
/// their order with the placed ones left out, so here they are the sets and a mark on each placed one.
struct Packer {
    width: i32,
    fixed_order: bool,
    total: i32,
    sets: Vec<(i32, i32)>,
    placed: Vec<bool>,
    left: usize,
    best: Option<Block>,
    best_key: (i32, f32, i32),
    leaves: i32,
    taken: Taken,
    cells: Vec<(i32, i32, i32)>,
}

/// The cells the search has taken, as a set of [`cell_key`]s: Kotlin's `HashSet<Long>`, two cells with one key (a
/// block 64 or more wide) one member, as there. Kept as flags, since the search asks it at every step.
struct Taken(Vec<bool>);

impl Taken {
    fn new(width: i32) -> Self {
        // Rows past the fourth are only ever looked at, never taken, and every key the search makes is below this.
        Taken(vec![false; usize::try_from(64 * (MAX_ROWS + 2) + width.max(0) + 1).unwrap_or_default()])
    }

    fn contains(&self, key: i64) -> bool {
        usize::try_from(key).ok().and_then(|i| self.0.get(i)).copied().unwrap_or(false)
    }

    fn set(&mut self, key: i64, on: bool) {
        if let Some(flag) = usize::try_from(key).ok().and_then(|i| self.0.get_mut(i)) {
            *flag = on;
        }
    }
}

/// Where a set goes at the first free cell: across, this many cells, or a two-of standing up.
#[derive(Debug, Clone, Copy)]
enum Spot {
    Across(i32),
    Standing,
}

impl Packer {
    fn finish(&mut self, moves: i32) {
        self.leaves += 1;
        let h = self.cells.iter().map(|cell| cell.0).max().unwrap_or_default() + 1;
        let mut occupied = Taken::new(self.width);
        for cell in &self.cells {
            occupied.set(cell_key(cell.0, cell.1), true);
        }
        // The last line's columns, which are apart, sorted, are 0, 1, 2…: the largest of them is one fewer than
        // their count.
        let last = self.cells.iter().filter(|cell| cell.0 == h - 1).map(|cell| cell.1);
        let ends = last.clone().count();
        let clean = last.max().is_none_or(|most| usize::try_from(most).is_ok_and(|most| most + 1 == ends))
            && (0..h - 1).all(|r| (0..self.width).all(|c| occupied.contains(cell_key(r, c))));
        let holes = self.width * h - self.total;
        let key = (i32::from(!clean), float(holes) + float(moves) * MOVE, h);
        let best = self.best_key;
        if key.0 < best.0
            || (key.0 == best.0 && (key.1 < best.1 - 1e-4 || ((key.1 - best.1).abs() < 1e-4 && key.2 < best.2)))
        {
            self.best_key = key;
            self.best = Some(Block { width: self.width, height: h, cells: self.cells.clone(), holes, clean, moves });
        }
    }

    /// The places a set of `n` copies may take at the first free cell (`r`, `c`), whose line has `run` free cells:
    /// across, and for a two-of standing up too.
    fn options(&self, n: i32, r: i32, c: i32, run: i32) -> [Option<Spot>; 2] {
        [
            (n <= run).then_some(Spot::Across(n)),
            (n == 2 && r + 1 < MAX_ROWS && !self.taken.contains(cell_key(r + 1, c))).then_some(Spot::Standing),
        ]
    }

    fn mark(&mut self, spot: Spot, r: i32, c: i32, card: Option<i32>) {
        let mut cell = |row: i32, col: i32| {
            self.taken.set(cell_key(row, col), card.is_some());
            if let Some(card) = card {
                self.cells.push((row, col, card));
            }
        };
        match spot {
            Spot::Across(n) => (0..n).for_each(|it| cell(r, c + it)),
            Spot::Standing => {
                cell(r, c);
                cell(r + 1, c);
            }
        }
    }

    fn place(&mut self, idx: usize, spot: Spot, r: i32, c: i32, moved: i32) {
        let before = self.cells.len();
        self.mark(spot, r, c, Some(self.sets[idx].0));
        self.placed[idx] = true;
        self.left -= 1;
        self.go(moved);
        self.placed[idx] = false;
        self.left += 1;
        self.cells.truncate(before);
        self.mark(spot, r, c, None);
    }

    fn go(&mut self, moves: i32) {
        if self.leaves > LEAF_LIMIT {
            return;
        }
        if self.left == 0 {
            self.finish(moves);
            return;
        }
        let mut r = 0;
        let c = loop {
            if let Some(c) = (0..self.width).find(|it| !self.taken.contains(cell_key(r, *it))) {
                break c;
            }
            r += 1;
        };
        if r >= MAX_ROWS {
            return;
        }
        let mut run = 0;
        while c + run < self.width && !self.taken.contains(cell_key(r, c + run)) {
            run += 1;
        }
        let first = self.placed.iter().position(|placed| !placed).unwrap_or_default();
        let next = self.options(self.sets[first].1, r, c, run);
        for spot in next.into_iter().flatten() {
            self.place(first, spot, r, c, moves);
        }
        if next.iter().all(Option::is_none) {
            // Automatic packing can fill a hole. Never jump over an explicitly positioned set.
            if !self.fixed_order {
                for idx in first + 1..self.sets.len() {
                    if self.placed[idx] {
                        continue;
                    }
                    let opts = self.options(self.sets[idx].1, r, c, run);
                    if opts.iter().any(Option::is_some) {
                        for spot in opts.into_iter().flatten() {
                            self.place(idx, spot, r, c, moves + 1);
                        }
                        break;
                    }
                }
            }
            // …or the line ends here, its cells left empty.
            for it in c..c + run {
                self.taken.set(cell_key(r, it), true);
            }
            self.go(moves);
            for it in c..c + run {
                self.taken.set(cell_key(r, it), false);
            }
        }
    }
}

/// `GroupBands.pack`: the best block `width` wide for `sets`, in order, or `None` when none is. Asked only with a
/// width of one or more and a set or more, as `Solver` asks it: with no width Kotlin's search never ends.
pub(crate) fn pack(sets: &[(i32, i32)], width: i32, fixed_order: bool) -> Option<Block> {
    let total: i32 = sets.iter().map(|set| set.1).sum();
    // More than the rows can hold fits in no order.
    if total > width.saturating_mul(MAX_ROWS) {
        return None;
    }
    let mut packer = Packer {
        width,
        fixed_order,
        total,
        sets: sets.to_vec(),
        placed: vec![false; sets.len()],
        left: sets.len(),
        best: None,
        best_key: (i32::MAX, f32::MAX, i32::MAX),
        leaves: 0,
        taken: Taken::new(width),
        cells: Vec::new(),
    };
    packer.go(0);
    packer.best
}

/// `GroupBands.blockCost`: what a block's shape costs a group of `n` cards.
pub(crate) fn block_cost(b: &Block, n: i32) -> f32 {
    let mut cost = float(b.holes) * 3.0 + (if b.clean { 0.0 } else { 40.0 }) + float(b.moves) * MOVE;
    let glance = GLANCE.max(float_to_int((float(n) / float(MAX_ROWS)).ceil()));
    cost += float((b.width - glance).max(0)) * 4.0;
    if b.height == 1 && n > 3 {
        cost += 2.0;
    }
    cost += (float(b.width) - float(b.height) * 1.4).abs() * 0.3;
    cost
}

// ---- the deck's bands ------------------------------------------------------

/// A group's block as placed in a stack.
#[derive(Debug, Clone)]
struct Placed {
    group: usize,
    block: Rc<Block>,
}

/// A band: one height, its stacks side by side.
#[derive(Debug, Clone)]
struct Band {
    height: i32,
    stacks: Vec<Vec<Placed>>,
}

/// `GroupBands.Solved`: the deck's bands at one width, and what they cost.
#[derive(Debug)]
struct Solved {
    cost: f32,
    width: i32,
    bands: Vec<Band>,
}

impl Solved {
    fn rows(&self) -> i32 {
        self.bands.iter().map(|band| band.height).sum()
    }

    /// The most gaps across any band, between its stacks.
    fn span_x(&self) -> i32 {
        self.bands.iter().map(|band| position(band.stacks.len()) - 1).max().unwrap_or(0)
    }

    /// The most gaps down the deck, between bands and stacked blocks.
    fn span_y(&self) -> i32 {
        self.bands
            .iter()
            .enumerate()
            .map(|(i, band)| position(i) + band.stacks.iter().map(|stack| position(stack.len())).max().unwrap_or(1) - 1)
            .max()
            .unwrap_or(0)
    }

    fn to_layout(&self, ids: &[i32], groups: &[Group]) -> BandLayout {
        let mut row = vec![0; ids.len()];
        let mut col = vec![0; ids.len()];
        let mut block_of = vec![0; ids.len()];
        let mut blocks = Vec::new();
        let mut top = 0;
        for (bi, band) in self.bands.iter().enumerate() {
            let mut left = 0;
            for (si, stack) in band.stacks.iter().enumerate() {
                let mut y = top;
                for (above, placed) in stack.iter().enumerate() {
                    let group = &groups[placed.group];
                    let b = &placed.block;
                    let index = position(blocks.len());
                    blocks.push(BandBlock {
                        key: group.key.clone(),
                        row: y,
                        col: left,
                        width: b.width,
                        height: b.height,
                        band: position(bi),
                        stack: position(si),
                        above: position(above),
                    });
                    // Each cell of a card goes to that card's next position in the deck.
                    let mut waiting: HashMap<i32, VecDeque<usize>> = HashMap::new();
                    for p in &group.positions {
                        waiting.entry(ids[*p]).or_default().push_back(*p);
                    }
                    let mut cells = b.cells.clone();
                    cells.sort_by_key(|cell| (cell.0, cell.1));
                    for (r, c, card) in cells {
                        if let Some(p) = waiting.get_mut(&card).and_then(VecDeque::pop_front) {
                            row[p] = y + r;
                            col[p] = left + c;
                            block_of[p] = index;
                        }
                    }
                    y += b.height;
                }
                left += stack.first().map_or(0, |placed| placed.block.width);
            }
            top += band.height;
        }
        BandLayout { columns: self.width, rows: top, row, col, block: block_of, blocks }
    }
}

fn position(i: usize) -> i32 {
    i32::try_from(i).unwrap_or(i32::MAX)
}

/// `GroupBands.PackMemo`: each group's best block at each width, packed once.
struct PackMemo {
    groups: Rc<Vec<Group>>,
    packs: HashMap<(usize, i32), Option<Rc<Block>>>,
}

impl PackMemo {
    fn new(groups: Rc<Vec<Group>>) -> Self {
        PackMemo { groups, packs: HashMap::new() }
    }

    fn get(&mut self, group: usize, width: i32) -> Option<Rc<Block>> {
        if let Some(found) = self.packs.get(&(group, width)) {
            return found.clone();
        }
        let g = &self.groups[group];
        let found = pack(&g.sets, width, g.fixed_order).map(Rc::new);
        self.packs.insert((group, width), found.clone());
        found
    }
}

/// Whether a cost is Kotlin's `Float.MAX_VALUE`, with which the solver's search says there is no way, compared exactly
/// as Kotlin compares it.
#[allow(clippy::float_cmp)]
fn no_way(cost: f32) -> bool {
    cost == f32::MAX
}

/// The bands from a group on, as a list each band of which points at the rest: the best of a group's ways keeps the
/// best rest it was built on without copying it.
#[derive(Debug)]
struct Bands {
    band: Band,
    rest: Option<Rc<Bands>>,
}

/// How [`Solver::grow`] hands on each way to fill a band: its cost, its stacks, the group after it and the width it
/// used.
type Weigh<'a> = &'a mut dyn FnMut(f32, &[Vec<Placed>], usize, i32);

/// `GroupBands.Solver`: the deck's best bands at one width.
///
/// Kotlin finds the best bands from group `i` on by recursion, remembering each; every answer depends only on those
/// of later groups, so here they are worked out from the last group back, which gives each the same value. A band's
/// ways to be filled are met in Kotlin's order, each weighed as it is met rather than listed first.
struct Solver<'a> {
    groups: &'a [Group],
    width: i32,
    /// Each group's blocks, one a width, each with what it costs here, worked out once: Kotlin asks the same cost of a
    /// block again at every turn of the search, and gets the same answer.
    options: Vec<Vec<(Rc<Block>, f32)>>,
}

impl<'a> Solver<'a> {
    fn new(
        groups: &'a [Group],
        width: i32,
        memory: Option<&'a BandMemory>,
        packs: &mut dyn FnMut(usize, i32) -> Option<Rc<Block>>,
    ) -> Self {
        // `cost(q, b)`: the block's shape, and the memory's shape for the group when the block is not it.
        let cost = |q: usize, b: &Block| {
            let mut c = block_cost(b, groups[q].size());
            let key = groups[q].key.as_deref().unwrap_or(UNGROUPED);
            if let Some(was) = memory.and_then(|memory| memory.shape(key))
                && was != (b.width, b.height)
            {
                c += KEEP;
            }
            c
        };
        let options = groups
            .iter()
            .enumerate()
            .map(|(q, g)| {
                let widest = g.sets.iter().map(|set| set.1).max().unwrap_or_default();
                (widest..=g.size().min(width))
                    .filter_map(|w| packs(q, w))
                    .map(|b| {
                        let c = cost(q, &b);
                        (b, c)
                    })
                    .collect()
            })
            .collect();
        Solver { groups, width, options }
    }

    fn solve(&self) -> Option<Solved> {
        if self.options.iter().any(Vec::is_empty) {
            return None;
        }
        let k = self.groups.len();
        // `best(i)`: the least cost from group i on, and its bands.
        let mut best: Vec<(f32, Option<Rc<Bands>>)> = vec![(f32::MAX, None); k + 1];
        best[k] = (0.0, None);
        for i in (0..k).rev() {
            let mut found: (f32, Option<Rc<Bands>>) = (f32::MAX, None);
            for h in 1..=MAX_ROWS {
                let mut weigh = |cost: f32, stacks: &[Vec<Placed>], next: usize, used: i32| {
                    let short = self.width - used;
                    let cost = cost + if next == k { float(short * h) * 1.2 } else { float(short * h) * 3.0 };
                    let (rest, bands) = &best[next];
                    if no_way(*rest) {
                        return;
                    }
                    let total = cost + rest + 1.0;
                    if total < found.0 - 1e-4 {
                        let band = Band { height: h, stacks: stacks.to_vec() };
                        found = (total, Some(Rc::new(Bands { band, rest: bands.clone() })));
                    }
                };
                self.grow(h, i, 0, &mut Vec::new(), 0.0, &mut weigh);
            }
            best[i] = found;
        }
        let (c, mut bands) = best.swap_remove(0);
        if no_way(c) {
            return None;
        }
        let mut all = Vec::new();
        while let Some(node) = bands {
            all.push(node.band.clone());
            bands = node.rest.as_ref().map(Rc::clone);
        }
        Some(Solved { cost: c, width: self.width, bands: all })
    }

    /// `band(i, h)`'s search: every way to fill a band `tall` high from group `pos` on, handed to `weigh` in Kotlin's
    /// order with its cost, its stacks, the group after it and the width it used.
    fn grow(&self, tall: i32, pos: usize, used: i32, stacks: &mut Vec<Vec<Placed>>, cost: f32, weigh: Weigh<'_>) {
        let count = self.groups.len();
        if !stacks.is_empty() && (pos == count || used == self.width) {
            weigh(cost, stacks, pos, used);
            return;
        }
        if pos == count {
            return;
        }
        for (b, own) in &self.options[pos] {
            if b.height > tall || used + b.width > self.width {
                continue;
            }
            let first = cost + own;
            let mut height = b.height;
            let mut stack = vec![Placed { group: pos, block: Rc::clone(b) }];
            stacks.push(stack.clone());
            self.grow(tall, pos + 1, used + b.width, stacks, first + float((tall - height) * b.width) * 2.5, weigh);
            stacks.pop();
            // …or more blocks of the same width under it.
            let mut q = pos + 1;
            let mut sum = first;
            while q < count && height < tall {
                let mut fit: Option<(&Rc<Block>, f32)> = None;
                for (under, here) in
                    self.options[q].iter().filter(|(o, _)| o.width == b.width && height + o.height <= tall)
                {
                    if fit.is_none_or(|(_, least)| compare(least, *here).is_gt()) {
                        fit = Some((under, *here));
                    }
                }
                let Some((under, here)) = fit else { break };
                stack.push(Placed { group: q, block: Rc::clone(under) });
                sum += here;
                height += under.height;
                q += 1;
                stacks.push(stack.clone());
                self.grow(tall, q, used + b.width, stacks, sum + float((tall - height) * b.width) * 2.5, weigh);
                stacks.pop();
            }
        }
        // A band may close short here, when nothing else fits.
        if !stacks.is_empty() {
            weigh(cost, stacks, pos, used);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_past_every_row_is_left_at_once() {
        let twos = |n: i32| (0..n).map(|card| (card, 2)).collect::<Vec<_>>();
        assert!(pack(&twos(60), 26, false).is_none());
        assert!(pack(&twos(20), 10, false).is_some());
    }
}
