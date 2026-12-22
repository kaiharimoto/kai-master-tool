//! `core/present/stage/DeckStage.kt`: the three ways a deck is told, as pure layout: given the deck, the deck slides in
//! order and which is showing, where every copy stands, how bright and how lifted. The presenter only glides between
//! frames ([`crate::present::play::present_show::between`]).
//!
//! - **Spotlight**: the whole deck as the builder lays it, the cards talked about lit, those before still bright.
//! - **Slides**: what is talked about, large; the whole deck only on demand.
//! - **Build-up**: only the cards talked about so far, laid out as a deck that fills the stage.
//!
//! Parity lane: `present-stage`.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::kotlin;
use crate::kotlinx::Map;
use crate::layout::group_bands::{self, BandInput, GroupArrangement};
use crate::layout::group_pieces::{self, PieceLayout};
use crate::layout::group_rows::{self, RowInput};
use crate::layout::{at_least, compare, double_to_int, float, max, min, narrow};
use crate::present::present_model::{DeckFocus, DeckSnapshot, Presentation};
use crate::present::stage::webcam_layout::Box;
use crate::present::{put, size};

/// `StageCard`: one copy on the stage.
#[derive(Debug, Clone, PartialEq)]
pub struct StageCard {
    /// Which copy: `M:1234#0`, its section, passcode and which of its copies.
    pub key: String,
    /// Its passcode.
    pub id: i32,
    /// Where it stands.
    pub place: Box,
    /// How bright.
    pub alpha: f32,
    /// 0 at rest, 1 lifted and lit.
    pub emphasis: f32,
    /// Its group.
    pub group: Option<String>,
    /// Which sides face out of its piece: left 1, top 2, right 4, bottom 8.
    pub outer: i32,
    /// How many copies it stands for, when it is more than one.
    pub badge: i32,
}

/// `StageLabel`: a group's name over its piece.
#[derive(Debug, Clone, PartialEq)]
pub struct StageLabel {
    /// The group.
    pub group: String,
    /// Its name.
    pub text: String,
    /// Its colour's index.
    pub color: i32,
    /// Where it stands.
    pub place: Box,
    /// How bright.
    pub alpha: f32,
}

/// `StageNote`: the note beside the deck.
#[derive(Debug, Clone, PartialEq)]
pub struct StageNote {
    /// Its title.
    pub title: String,
    /// Its words.
    pub text: String,
    /// Where it stands.
    pub place: Box,
}

/// `StageFrame`: everything a deck slide draws at rest.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StageFrame {
    /// The cards.
    pub cards: Vec<StageCard>,
    /// The groups' names.
    pub labels: Vec<StageLabel>,
    /// The note.
    pub note: Option<StageNote>,
    /// Each group's colour index.
    pub colors: Map<String, i32>,
}

impl StageFrame {
    /// `card(key)`: the last by that key.
    #[must_use]
    pub fn card(&self, key: &str) -> Option<&StageCard> {
        self.cards.iter().rfind(|c| c.key == key)
    }

    /// The width of its widest card, 0 with none.
    pub(crate) fn widest(&self) -> f32 {
        self.cards.iter().map(|c| c.place.w).reduce(max).unwrap_or(0.0)
    }
}

/// `CARD_ASPECT`: a card's width over its height.
pub const CARD_ASPECT: f32 = 59.0 / 86.0;
/// `GAP_SHARE`: room between pieces, as a share of a card's width.
pub const GAP_SHARE: f32 = 0.16;
/// `LABEL_SHARE`: room for a group's name.
pub const LABEL_SHARE: f32 = 0.2;
/// `SIDE_LANE`: the note's share of the stage, beside the deck.
pub const SIDE_LANE: f32 = 0.3;
/// `BOTTOM_LANE`: and under it.
pub const BOTTOM_LANE: f32 = 0.24;
/// `ONE_CARD`: the most one card takes of the stage's height.
pub const ONE_CARD: f32 = 0.92;

const SECTION_GAP: f32 = 0.35;

/// `key(section, id, copy)`.
#[must_use]
pub fn key(section: &str, id: i32, copy: i32) -> String {
    format!("{section}:{id}#{copy}")
}

/// `idOf(key)`: the passcode in a key.
#[must_use]
pub fn id_of(key: &str) -> Option<i32> {
    let after = key.split_once(':').map_or(key, |(_, rest)| rest);
    kotlin::to_int_or_null(after.split_once('#').map_or(after, |(id, _)| id))
}

/// `Copy`: one copy of the deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    /// Its key.
    pub key: String,
    /// Its passcode.
    pub id: i32,
    /// Its section.
    pub section: &'static str,
}

/// `copies(deck)`: every copy, in the deck's order.
#[must_use]
pub fn copies(deck: &DeckSnapshot) -> Vec<Copy> {
    let mut out = Vec::new();
    for section in [DeckSnapshot::SECTION_MAIN, DeckSnapshot::SECTION_EXTRA, DeckSnapshot::SECTION_SIDE] {
        let mut seen: HashMap<i32, i32> = HashMap::new();
        for id in deck.section(section) {
            let n = seen.entry(*id).or_insert(0);
            out.push(Copy { key: key(section, *id, *n), id: *id, section });
            *n += 1;
        }
    }
    out
}

fn is_in(section: &str, sections: &[String]) -> bool {
    sections.is_empty() || sections.iter().any(|s| s == section)
}

/// `focused(deck, focus)`: the copies it names, by key, in the deck's order: whole groups, every copy of its cards, and
/// single copies; or its sections of the whole deck.
#[must_use]
pub fn focused(deck: &DeckSnapshot, focus: &DeckFocus) -> Vec<String> {
    let named = |c: &Copy| {
        if focus.all {
            return is_in(c.section, &focus.sections);
        }
        focus.copies.contains(&c.key)
            || focus.cards.contains(&c.id)
            || deck.group_of(c.id).is_some_and(|g| focus.groups.iter().any(|it| it == g))
    };
    copies(deck).into_iter().filter(named).map(|c| c.key).collect()
}

/// How [`frame`] is asked: the deck's steps, how they are told, which is showing and where.
#[derive(Debug, Clone)]
pub struct Telling<'a> {
    /// Each deck slide's focus, in order.
    pub steps: &'a [DeckFocus],
    /// The presentation's style.
    pub style: &'a str,
    /// Which step is showing.
    pub step: i32,
    /// The room it has.
    pub stage: &'a Box,
    /// The whole deck whatever the style, the step's focus marked.
    pub overview: bool,
    /// How bright the cards not talked about stay.
    pub dim: f32,
}

fn colors(deck: &DeckSnapshot) -> Map<String, i32> {
    let mut out = Map::default();
    for g in &deck.groups {
        put(&mut out, g.id.clone(), g.color);
    }
    out
}

/// `frame(deck, steps, style, step, stage, overview, dim)`: the deck at rest on one of its slides.
#[must_use]
pub fn frame(deck: &DeckSnapshot, telling: &Telling<'_>) -> StageFrame {
    let Telling { steps, style, step, stage, overview, dim } = *telling;
    if deck.is_empty() {
        return StageFrame::default();
    }
    let focus = usize::try_from(step).ok().and_then(|i| steps.get(i)).cloned().unwrap_or_else(DeckFocus::whole);
    let lit = focused(deck, &focus);
    let (note, title) = (kotlin::trim(&focus.note), kotlin::trim(&focus.title));
    let wants = !overview && focus.note_place != DeckFocus::NOTE_NONE && !(note.is_empty() && title.is_empty());
    let laned = |aspect: f32| split(stage, wants, &focus.note_place, aspect, title, note);
    let mut out = if overview || style == Presentation::STYLE_SPOTLIGHT || focus.all {
        let reveal = (style == Presentation::STYLE_BUILD_UP && overview).then(|| revealed(deck, steps, step));
        let (area, note) = laned(deck_aspect(deck, None));
        let sections = if focus.all { focus.sections.as_slice() } else { &[] };
        let mut placed = whole(deck, &area, None, sections);
        let any_lit = !focus.all && !lit.is_empty();
        // Spotlight keeps what it has shown: the cards of earlier steps stay bright, only this step's are lifted.
        let keep = style == Presentation::STYLE_SPOTLIGHT && !focus.all;
        let seen = if keep { revealed(deck, steps, step) } else { Vec::new() };
        let shown_steps = steps.iter().take(usize::try_from(step.wrapping_add(1)).unwrap_or(0));
        let seen_groups: Vec<&String> =
            if keep { shown_steps.filter(|s| !s.all).flat_map(|s| &s.groups).collect() } else { Vec::new() };
        for c in &mut placed.cards {
            let on = lit.contains(&c.key);
            c.alpha = if reveal.as_ref().is_some_and(|r| !r.contains(&c.key)) {
                dim * 0.5
            } else if !any_lit || on || seen.contains(&c.key) {
                1.0
            } else {
                dim
            };
            c.emphasis = if any_lit && on { 1.0 } else { 0.0 };
        }
        for l in &mut placed.labels {
            let bright = !any_lit || focus.groups.contains(&l.group) || seen_groups.contains(&&l.group);
            l.alpha = if bright { 1.0 } else { dim };
        }
        StageFrame { note, ..placed }
    } else if style == Presentation::STYLE_BUILD_UP {
        let reveal = revealed(deck, steps, step);
        let (area, note) = laned(deck_aspect(deck, Some(&reveal)));
        let mut placed = whole(deck, &area, Some(&reveal), &[]);
        for c in &mut placed.cards {
            c.emphasis = if lit.contains(&c.key) { 1.0 } else { 0.0 };
        }
        StageFrame { note, ..placed }
    } else {
        // One copy of each card talked about, large, with its count.
        let mut firsts: Vec<(Copy, i32)> = Vec::new();
        for c in copies(deck).into_iter().filter(|c| lit.contains(&c.key)) {
            match firsts.iter_mut().find(|(first, _)| first.section == c.section && first.id == c.id) {
                Some((_, n)) => *n += 1,
                None => firsts.push((c, 1)),
            }
        }
        let (area, note) = laned(slides_aspect(size(firsts.len())));
        StageFrame { cards: large(deck, &firsts, &area), note, ..StageFrame::default() }
    };
    out.colors = colors(deck);
    out
}

/// `revealed(deck, steps, step)`: the copies shown by a step, by key: every focus up to it but a whole deck's, which
/// shows everything and reveals nothing for the steps after it.
#[must_use]
pub fn revealed(deck: &DeckSnapshot, steps: &[DeckFocus], step: i32) -> Vec<String> {
    let upto = usize::try_from(step.wrapping_add(1)).unwrap_or(0);
    let mut out: Vec<String> = Vec::new();
    for focus in steps.iter().take(upto).filter(|f| !f.all) {
        for key in focused(deck, focus) {
            if !out.contains(&key) {
                out.push(key);
            }
        }
    }
    out
}

/// `split`: the stage with a lane for the note beside or under the deck, wherever the deck is drawn larger.
fn split(stage: &Box, wants: bool, place: &str, aspect: f32, title: &str, note: &str) -> (Box, Option<StageNote>) {
    if !wants {
        return (stage.clone(), None);
    }
    let gap = 36.0;
    let across = stage.w * (1.0 - SIDE_LANE);
    let side = (
        Box::new(stage.x, stage.y, across - gap, stage.h),
        Box::new(stage.x + across, stage.y, stage.w * SIDE_LANE, stage.h),
    );
    let down = stage.h * (1.0 - BOTTOM_LANE);
    let bottom = (
        Box::new(stage.x, stage.y, stage.w, down - gap),
        Box::new(stage.x, stage.y + down, stage.w, stage.h * BOTTOM_LANE),
    );
    let beside = match place {
        DeckFocus::NOTE_SIDE => true,
        DeckFocus::NOTE_BOTTOM => false,
        _ => side.0.fitted(aspect).area() >= bottom.0.fitted(aspect).area(),
    };
    let (area, lane) = if beside { side } else { bottom };
    (area, Some(StageNote { title: title.to_string(), text: note.to_string(), place: lane }))
}

/// `ceil(n / per.toDouble())`, as a float.
fn rows_of(n: i32, per: i32) -> f32 {
    narrow((f64::from(n) / f64::from(per)).ceil())
}

/// `deckAspect(deck, only)`: roughly the shape the whole deck takes, or those copies of it.
fn deck_aspect(deck: &DeckSnapshot, only: Option<&[String]>) -> f32 {
    let shown: Vec<Copy> = copies(deck).into_iter().filter(|c| only.is_none_or(|o| o.contains(&c.key))).collect();
    let main = size(shown.iter().filter(|c| c.section == DeckSnapshot::SECTION_MAIN).count());
    let others = size(shown.len()) - main;
    let cols =
        if main <= 0 { others.clamp(1, 15) } else { double_to_int((f64::from(main) * 2.2).sqrt().ceil()).clamp(5, 15) };
    let rows = rows_of(main, cols) + rows_of(others, 15) * float(cols) / 15.0;
    float(cols) * CARD_ASPECT / max(rows, 1.0)
}

fn slides_aspect(n: i32) -> f32 {
    match n {
        i32::MIN..=1 => CARD_ASPECT,
        2..=3 => float(n) * CARD_ASPECT,
        _ => 2.2,
    }
}

/// How many card heights `n` cards take, `per` to a row, each `w` card widths wide.
fn rows_down(n: i32, per: i32, w: f32) -> f32 {
    if n == 0 { 0.0 } else { rows_of(n, per) * w / CARD_ASPECT }
}

/// `whole(deck, area, only, sections)`: the whole deck, or those copies or sections of it, filling the area: the Main
/// Deck in its arrangement with its groups as pieces, the Extra and Side Decks in rows under it or in a column beside it,
/// whichever draws larger.
#[must_use]
#[allow(clippy::too_many_lines)] // Kotlin's one piece of arithmetic, each number read by those after it.
pub fn whole(deck: &DeckSnapshot, area: &Box, only: Option<&[String]>, sections: &[String]) -> StageFrame {
    let all: Vec<Copy> = copies(deck)
        .into_iter()
        .filter(|c| only.is_none_or(|o| o.contains(&c.key)) && is_in(c.section, sections))
        .collect();
    if all.is_empty() || area.w <= 0.0 || area.h <= 0.0 {
        return StageFrame::default();
    }
    let of = |section: &str| all.iter().filter(|c| c.section == section).collect::<Vec<_>>();
    let (main, extra, side) =
        (of(DeckSnapshot::SECTION_MAIN), of(DeckSnapshot::SECTION_EXTRA), of(DeckSnapshot::SECTION_SIDE));
    let (extras, sides) = (size(extra.len()), size(side.len()));
    let keys: Vec<Option<String>> = main.iter().map(|c| deck.group_of(c.id).map(String::from)).collect();
    let grouped = keys.iter().any(Option::is_some);
    let pieces = (!main.is_empty()).then(|| main_pieces(deck, &main, &keys, area, extras, sides));

    // Everything below is in card widths until the card's own width is known.
    let label_share = if grouped { LABEL_SHARE } else { 0.0 };
    let (main_across, main_down) = pieces.as_ref().map_or((0.0, 0.0), |p| {
        (
            float(p.columns) + float(p.span_x()) * GAP_SHARE,
            float(p.row_count()) / CARD_ASPECT + float(p.span_y()) * (GAP_SHARE + label_share) + label_share,
        )
    });
    // Below: rows under the Main Deck, fifteen across its width, as the builder draws them.
    let bare = pieces.is_none();
    let below_cols = if bare { extras.max(sides).clamp(1, 15) } else { 15 };
    let below_w = if bare { 1.0 } else { main_across / float(below_cols) };
    let below_across = if bare { float(below_cols) } else { main_across };
    let stacked = |n: i32, first: bool| {
        if n == 0 { 0.0 } else { (if first { 0.0 } else { SECTION_GAP }) + rows_down(n, below_cols, below_w) }
    };
    let below_down = main_down + stacked(extras, bare) + stacked(sides, bare && extras == 0);
    let under_card = min(area.w / below_across, area.h / at_least(below_down, 0.01));

    // Beside: a column of their own at the Main Deck's card size, what a wide stage has room for.
    let beside_down = |k: i32| {
        let gap = if extras > 0 && sides > 0 { SECTION_GAP } else { 0.0 };
        max(main_down, rows_down(extras, k, 1.0) + rows_down(sides, k, 1.0) + gap)
    };
    let (mut beside_cols, mut side_card) = (0, 0.0);
    if !bare && (extras > 0 || sides > 0) {
        for k in 2..=8 {
            let w = min(area.w / (main_across + SECTION_GAP + float(k)), area.h / beside_down(k));
            if w > side_card {
                (beside_cols, side_card) = (k, w);
            }
        }
    }
    let beside = side_card > under_card * 1.02;
    let cw = if beside { side_card } else { under_card };
    let (gap, label, ch) = (cw * GAP_SHARE, cw * label_share, cw / CARD_ASPECT);
    let total_w = (if beside { main_across + SECTION_GAP + float(beside_cols) } else { below_across }) * cw;
    let total_h = (if beside { beside_down(beside_cols) } else { below_down }) * cw;
    let left = area.x + (area.w - total_w) / 2.0;
    let top0 = area.y + (area.h - total_h) / 2.0;
    let mut top = top0;

    let mut cards: Vec<StageCard> = Vec::with_capacity(all.len());
    let mut labels = Vec::new();
    let card = |c: &Copy, place: Box| StageCard {
        key: c.key.clone(),
        id: c.id,
        place,
        alpha: 1.0,
        emphasis: 0.0,
        group: deck.group_of(c.id).map(String::from),
        outer: 0,
        badge: 0,
    };
    if let Some(pieces) = &pieces {
        let y0 = top + label;
        for (i, c) in main.iter().enumerate() {
            let p = size(i);
            let x = left + float(pieces.col(p)) * cw + float(pieces.shift_x[i]) * gap;
            let y = y0 + float(pieces.row(p)) * ch + float(pieces.shift_y[i]) * (gap + label);
            let sides = pieces.outer_sides(p).unwrap_or_default();
            let outer = sides.iter().zip([1, 2, 4, 8]).filter(|(out, _)| **out).map(|(_, bit)| bit).sum();
            let outer = if keys[i].is_some() { outer } else { 0 };
            cards.push(StageCard { outer, ..card(c, Box::new(x, y, cw, ch)) });
        }
        if grouped {
            for g in deck.ordered() {
                let Some(edge) = pieces.label_edge(&keys, &g.id, 1.5) else { continue };
                let first = &cards[usize::try_from(edge.first).unwrap_or(0)].place;
                labels.push(StageLabel {
                    group: g.id.clone(),
                    text: g.name.clone(),
                    color: g.color,
                    place: Box::new(first.x, first.y - label, cw * float(edge.cells), label),
                    alpha: 1.0,
                });
            }
        }
        top += label + float(pieces.row_count()) * ch + float(pieces.span_y()) * (gap + label);
    }
    let mut other_top = if beside { top0 } else { top };
    let other_left = if beside { left + (main_across + SECTION_GAP) * cw } else { left };
    let per_row = if beside { beside_cols } else { below_cols };
    let w = if beside { cw } else { below_w * cw };
    let h = w / CARD_ASPECT;
    let mut first_block = true;
    for list in [&extra, &side] {
        if list.is_empty() {
            continue;
        }
        if !(first_block && (beside || bare)) {
            other_top += cw * SECTION_GAP;
        }
        first_block = false;
        for (i, c) in list.iter().enumerate() {
            let i = size(i);
            let place = Box::new(other_left + float(i % per_row) * w, other_top + float(i / per_row) * h, w, h);
            cards.push(card(c, place));
        }
        other_top += rows_of(size(list.len()), per_row) * h;
    }
    StageFrame { cards, labels, note: None, colors: colors(deck) }
}

/// `mainPieces`: the Main Deck in bands or rows of its groups, or as it stands at the width that draws the largest cards.
fn main_pieces(
    deck: &DeckSnapshot,
    main: &[&Copy],
    keys: &[Option<String>],
    area: &Box,
    extra: i32,
    side: i32,
) -> PieceLayout {
    let ids: Vec<i32> = main.iter().map(|c| c.id).collect();
    let order: Vec<String> = deck.ordered().iter().map(|g| g.id.clone()).collect();
    let other_rows = [extra, side].iter().map(|n| (n + 14) / 15).sum();
    let pane = (area.w, area.h);
    let aspect = 1.0 / CARD_ASPECT;
    let gap = area.w / 12.0 * GAP_SHARE;
    if keys.iter().any(Option::is_some) && deck.arrangement != GroupArrangement::AsIs.name() {
        let band = if deck.arrangement == GroupArrangement::Separate.name() {
            let input = RowInput {
                other_rows,
                card_aspect: aspect,
                gap_y: gap,
                set_order: &deck.fitted,
                ..RowInput::new(&ids, keys, &order, pane)
            };
            // Kotlin divides by the widths it is given, and is given none here.
            group_rows::layout(&input).ok().flatten()
        } else {
            let input = BandInput {
                other_rows,
                card_aspect: aspect,
                gap_x: gap,
                gap_y: gap,
                set_order: &deck.fitted,
                ..BandInput::new(&ids, keys, &order, pane)
            };
            group_bands::layout(&input, None)
        };
        if let Some(band) = band {
            return band.pieces();
        }
    }
    // As is, or no groups: the deck's own order, the column count that draws the largest cards, the fewest on a tie.
    let n = size(ids.len());
    let drawn = |c: i32| {
        let layout = group_pieces::of(keys, c);
        let across = float(c) + float(layout.span_x()) * GAP_SHARE;
        let others = float(other_rows) * (across / 15.0) / CARD_ASPECT;
        let down = float(layout.row_count()) / CARD_ASPECT + float(layout.span_y()) * GAP_SHARE + others;
        min(area.w / across, area.h / down)
    };
    let best = (n.min(5)..=n.min(15))
        .map(|c| (c, drawn(c)))
        .reduce(|best, it| if compare(best.1, it.1) == Ordering::Less { it } else { best });
    group_pieces::of(keys, best.map_or(10, |(c, _)| c))
}

/// `large`: the Slides style, each card once and as large as the area lets them all be, its count beside it.
fn large(deck: &DeckSnapshot, cards: &[(Copy, i32)], area: &Box) -> Vec<StageCard> {
    let made = |(c, count): &(Copy, i32), place: Box| StageCard {
        key: c.key.clone(),
        id: c.id,
        place,
        alpha: 1.0,
        emphasis: 0.0,
        group: deck.group_of(c.id).map(String::from),
        outer: 0,
        badge: if *count > 1 { *count } else { 0 },
    };
    if let [one] = cards {
        let w = min(area.h * ONE_CARD * CARD_ASPECT, area.w * 0.9);
        let h = w / CARD_ASPECT;
        return vec![made(one, Box::new(area.cx() - w / 2.0, area.cy() - h / 2.0, w, h))];
    }
    let n = size(cards.len());
    let gap_share = 0.08;
    let rows_in = |cols: i32| (n + cols - 1) / cols;
    let (mut best_cols, mut best_w) = (1, 0.0);
    for cols in 1..=n {
        let rows = rows_in(cols);
        let across = area.w / (float(cols) + float(cols - 1) * gap_share);
        let w = min(across, area.h / (float(rows) / CARD_ASPECT + float(rows - 1) * gap_share));
        if w > best_w {
            (best_cols, best_w) = (cols, w);
        }
    }
    let cw = min(best_w, area.h * ONE_CARD * CARD_ASPECT);
    let ch = cw / CARD_ASPECT;
    let gap = cw * gap_share;
    let rows = rows_in(best_cols);
    let total_h = float(rows) * ch + float(rows - 1) * gap;
    let top = area.y + (area.h - total_h) / 2.0;
    cards
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let (r, k) = (size(i) / best_cols, size(i) % best_cols);
            let in_row = if r == rows - 1 { n - r * best_cols } else { best_cols };
            let row_w = float(in_row) * cw + float(in_row - 1) * gap;
            let left = area.x + (area.w - row_w) / 2.0;
            made(it, Box::new(left + float(k) * (cw + gap), top + float(r) * (ch + gap), cw, ch))
        })
        .collect()
}
