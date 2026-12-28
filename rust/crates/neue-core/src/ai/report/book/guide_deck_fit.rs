//! `core/ai/report/book/GuideDeckFit.kt`: the deck in a reflowing guide as the builder shows it, its groups' pieces, tabs
//! and colours; what the builder holds as the page is written, never inferred from the guide or kept on it.
//!
//! Parity lane: `guide-export`.

use crate::everywhere::pow;
use std::fmt::Write as _;

use super::guide_card_art::{GuideCardArt, Strip};
use super::guide_facts::guide_overview_columns;
use super::pen::whole;
use super::svg_ink::{attr, esc};
use crate::deck::deck_groups::DeckGroups;
use crate::deck::group_marks;
use crate::kotlin::{self, double_to_string, float_to_string};
use crate::layout::group_bands::{self, BandInput, BandLayout};
use crate::layout::group_pieces::{self, PieceLayout};
use crate::layout::group_rows::{self, RowInput};
use crate::layout::{compare, float};

/// `GuideDeckFit`.
#[derive(Debug, Clone)]
pub struct GuideDeckFit {
    /// The deck's groups.
    pub groups: DeckGroups,
    /// Each card's passcode by its name.
    pub ids: Vec<(String, i32)>,
    /// The colour of each of the palette's places.
    pub palette: Vec<(i32, i32)>,
    /// The bands the builder shows now.
    pub shown: Option<BandLayout>,
    /// The deck they were laid out for.
    pub shown_ids: Vec<i32>,
}

const WIDTH: f32 = 560.0;
const PAD: f32 = 3.0;
const GAP: f32 = 7.0;
const BAND_GAP: f32 = 26.0;
const PANE: (f32, f32) = (1600.0, 900.0);
const NO_COLOUR: i32 = 0x22_2222;

fn percent(v: f32, total: f32) -> String {
    let share = kotlin::round_to_long(f64::from(v * 1_000_000.0 / total));
    double_to_string(crate::ai::long_to_double(share) / 10_000.0) + "%"
}

/// `ink(rgb)`: the words' colour on a group's, the builder's own threshold.
fn ink(rgb: i32) -> &'static str {
    let channel = |shift: i32| {
        let v = f64::from(rgb >> shift & 255) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { pow((v + 0.055) / 1.055, 2.4) }
    };
    if 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0) > 0.5 { "#000" } else { "#fff" }
}

fn hex(rgb: i32) -> String {
    format!("#{:06x}", rgb & 0xff_ffff)
}

/// Where the drawing's cards stand, in its own points.
struct Placed<'p> {
    pieces: &'p PieceLayout,
    w: f32,
    h: f32,
    height: f32,
}

impl Placed<'_> {
    fn x(&self, i: usize) -> f32 {
        PAD + float(self.pieces.col(whole(i))) * self.w + float(self.pieces.shift_x[i]) * GAP
    }

    fn y(&self, i: usize) -> f32 {
        20.0 + float(self.pieces.row(whole(i))) * self.h + float(self.pieces.shift_y[i]) * BAND_GAP
    }

    fn area(&self, left: f32, top: f32, wide: f32, tall: f32) -> String {
        format!(
            "left:{};top:{};width:{};height:{}",
            percent(left, WIDTH),
            percent(top, self.height),
            percent(wide, WIDTH),
            percent(tall, self.height)
        )
    }
}

impl GuideDeckFit {
    fn colour(&self, key: &str) -> i32 {
        let group = self.groups.groups.iter().find(|g| g.id == key);
        let held = group.and_then(|g| self.palette.iter().find(|(k, _)| *k == g.color));
        held.map_or(NO_COLOUR, |(_, rgb)| *rgb)
    }

    /// The pieces the deck is drawn in: the builder's own bands, else Fitted's, else Separate's, else as it is.
    fn pieces(
        &self,
        codes: &[i32],
        cells: &[Option<String>],
        order: &[String],
        main: bool,
        others: i32,
    ) -> PieceLayout {
        if !main {
            return group_pieces::of(cells, 15);
        }
        if let Some(shown) = self.shown.as_ref().filter(|s| self.shown_ids == codes && s.row.len() == codes.len()) {
            return shown.pieces();
        }
        let sets: Vec<i32> = self.groups.fitted.iter().map(|c| c.0).collect();
        let bands = BandInput {
            other_rows: others,
            gap_x: 12.0,
            gap_y: 24.0,
            set_order: &sets,
            ..BandInput::new(codes, cells, order, PANE)
        };
        let rows =
            RowInput { other_rows: others, gap_y: 24.0, set_order: &sets, ..RowInput::new(codes, cells, order, PANE) };
        let bands = group_bands::layout(&bands, None).or_else(|| group_rows::layout(&rows).ok().flatten());
        bands.map_or_else(|| group_pieces::of(cells, guide_overview_columns(whole(codes.len()))), |b| b.pieces())
    }

    /// `html(names, main, otherRows, art)`: one drawing that scales with its container, every print a card's link; none
    /// when the groups do not hold this deck.
    pub(super) fn html(&self, names: &[String], main: bool, others: i32, art: &GuideCardArt) -> Option<String> {
        if names.is_empty() || self.groups.is_empty() {
            return None;
        }
        let id = |name: &String| self.ids.iter().find(|(n, _)| n == name).map(|(_, id)| *id);
        let codes: Vec<i32> = names.iter().map(id).collect::<Option<_>>()?;
        // `groupOf`: a card given to a group that is gone is in none.
        let held = |g: &String| self.groups.groups.iter().any(|x| x.id == *g);
        let group = |id: &i32| {
            let given = self.groups.assignments.iter().find(|(c, _)| c.0 == *id);
            given.map(|(_, g)| g.clone()).filter(held)
        };
        let cells: Vec<Option<String>> = codes.iter().map(group).collect();
        if cells.iter().all(Option::is_none) {
            return None;
        }
        let ordered: Vec<_> = self.groups.ordered().into_iter().cloned().collect();
        let order: Vec<String> = ordered.iter().map(|g| g.id.clone()).collect();
        let pieces = self.pieces(&codes, &cells, &order, main, others);
        let w = (WIDTH - 2.0 * PAD - GAP * float(pieces.span_x())) / float(pieces.columns);
        if w <= 0.0 {
            return None;
        }
        let h = w * 76.0 / 52.0;
        let height = 20.0 + h * float(pieces.row_count()) + float(pieces.span_y()) * BAND_GAP + PAD;
        let at = Placed { pieces: &pieces, w, h, height };
        let frame = w * 0.035;
        let mut out = format!(
            r#"<span class="cg-fit-zone" style="aspect-ratio:{}/{}">"#,
            float_to_string(WIDTH),
            float_to_string(height)
        );
        // Only the outside of each piece is painted, behind the prints.
        for (i, key) in cells.iter().enumerate() {
            let Some(key) = key else { continue };
            let edges = pieces.outer_sides(whole(i)).unwrap_or_default();
            if edges.contains(&true) {
                let [left, top, right, bottom] = edges.map(|e| if e { frame } else { 0.0 });
                let area = at.area(at.x(i) - left, at.y(i) - top, w + left + right, h + top + bottom);
                let colour = hex(self.colour(key));
                let _ = write!(
                    out,
                    r#"<span class="cg-fit-edge" aria-hidden="true" style="{area};background:{colour}"></span>"#
                );
            }
        }
        let marks = group_marks::marks(&ordered);
        let mut told: Vec<&String> = Vec::new();
        for key in cells.iter().flatten() {
            if told.contains(&key) {
                continue;
            }
            told.push(key);
            let Some(group) = ordered.iter().find(|g| g.id == *key) else { continue };
            let name = &group.name;
            let length = kotlin::length(name);
            let Some(edge) = pieces.label_edge(&cells, key, (float(whole(length)) * 6.0 + 14.0) / w) else { continue };
            let rgb = self.colour(key);
            // One card leaves room for the builder's short mark; the full name stays accessible.
            let mark = marks.iter().find(|(id, _)| id == key).map_or("", |(_, m)| m);
            let tab = if edge.cells == 1 && length > 3 && !kotlin::is_blank(mark) { mark } else { name };
            let first = usize::try_from(edge.first).unwrap_or(0);
            let area = at.area(at.x(first) - frame, at.y(first) - 18.0, float(edge.cells) * w + 2.0 * frame, 18.0);
            let _ = write!(
                out,
                concat!(
                    r#"<span class="cg-fit-tab" role="img" aria-label="{0}" title="{0}" style="{1};color:{2}">"#,
                    r#"<span style="background:{3}">{4}</span></span>"#
                ),
                attr(name),
                area,
                ink(rgb),
                hex(rgb),
                esc(tab)
            );
        }
        let mut reading: Vec<usize> = (0..names.len()).collect();
        reading.sort_by(|a, b| compare(at.y(*a), at.y(*b)).then_with(|| compare(at.x(*a), at.x(*b))));
        for i in reading {
            let area = at.area(at.x(i), at.y(i), w, h);
            let print = art.strip(&names[i..=i], Strip { keep_missing: true, ..Strip::default() });
            let _ = write!(out, r#"<span class="cg-fit-cell" style="{area}">{print}</span>"#);
        }
        Some(out + "</span>")
    }
}
