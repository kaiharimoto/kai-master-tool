//! `core/world/desk/DeskGrid.kt`: how far the desktop's icon columns reach.
//!
//! Parity lane: `world-geometry`.

use crate::ai::double_to_int;

use super::app_ref::BuiltInApp;
use super::desk_model::IconCell;
use super::geometry::DeskArea;

/// `DeskGrid.TILE_W`.
pub const TILE_W: f64 = 88.0;
/// `DeskGrid.TILE_H`.
pub const TILE_H: f64 = 80.0;
/// `DeskGrid.GAP`.
pub const GAP: f64 = 8.0;
/// `DeskGrid.INSET`.
pub const INSET: f64 = 16.0;
/// `DeskGrid.MADE_HEAD`: the heading over Ai's apps.
pub const MADE_HEAD: f64 = 28.0;

/// `rows(height)`: how many tiles a column holds.
#[must_use]
pub fn rows(height: f64) -> i32 {
    double_to_int((height - INSET * 2.0 - MADE_HEAD) / TILE_H).max(1)
}

/// `columns(apps, rows)`: the built-ins, then Ai's `apps`, a column more each time one is full.
#[must_use]
pub fn columns(apps: i32, rows: i32) -> i32 {
    1 + if apps <= 0 { 0 } else { apps.wrapping_add(rows).wrapping_sub(1) / rows.max(1) }
}

/// How many apps the desk has of its own.
fn own_apps() -> i32 {
    i32::try_from(BuiltInApp::ENTRIES.len()).unwrap_or(i32::MAX)
}

/// `builtRows(height)`: how many of the built-ins a column holds, and never fewer than half, so that two columns do.
fn built_rows(height: f64) -> i32 {
    double_to_int((height - INSET) / TILE_H).clamp((own_apps() + 1) / 2, own_apps())
}

/// `built(height)`: how many columns the built-ins take, and so the first of Ai's.
#[must_use]
pub fn built(height: f64) -> i32 {
    if built_rows(height) < own_apps() { 2 } else { 1 }
}

/// `width(apps, height)`: how far the columns reach from the desktop's left edge.
#[must_use]
pub fn width(apps: i32, height: f64) -> f64 {
    let cols = built(height) + columns(apps, rows(height)) - 1;
    INSET + TILE_W * f64::from(cols) + GAP * f64::from(cols - 1)
}

/// `area(area, apps)`: `area` with its icon columns measured for `apps` apps.
#[must_use]
pub fn area(area: &DeskArea, apps: i32) -> DeskArea {
    DeskArea { icon_columns: width(apps, area.full.h), ..*area }
}

/// `left(col)`: where a column's left edge stands, dp.
#[must_use]
pub fn left(col: i32) -> f64 {
    INSET + (TILE_W + GAP) * f64::from(col)
}

/// `top(col, height)`: where a column's first tile stands: Ai's columns begin under their heading.
#[must_use]
pub fn top(col: i32, height: f64) -> f64 {
    INSET + if col >= built(height) { MADE_HEAD } else { 0.0 }
}

/// `deep(col, height)`: how many whole tiles stand in a column over the desktop's foot.
fn deep(col: i32, height: f64) -> i32 {
    double_to_int(((height - top(col, height)) / TILE_H).floor()).max(1)
}

/// `across(width)`: how many whole columns stand before the desktop's right edge.
fn across(width: f64) -> i32 {
    double_to_int(((width - INSET + GAP) / (TILE_W + GAP)).floor()).max(1)
}

/// `under(x, y, width, height)`: the cell nearest to a tile let go at a point, of those that are whole on the desktop.
#[must_use]
pub fn under(x: f64, y: f64, width: f64, height: f64) -> (i32, i32) {
    let col = double_to_int(((x - INSET) / (TILE_W + GAP) + 0.5).floor()).clamp(0, across(width) - 1);
    let row = double_to_int(((y - top(col, height)) / TILE_H + 0.5).floor()).clamp(0, deep(col, height) - 1);
    (col, row)
}

/// `cells(made, own, width, height)`: each icon's cell, the built-ins and then Ai's `made`. One the person moved stands
/// where they put it while that cell is whole on the desktop, and in its own place where it is not; where another was put in
/// an icon's own place, it takes the first one free; of two put in one cell, the one put there last stands in it (B959).
#[must_use]
pub fn cells(made: &[String], own: &[IconCell], width: f64, height: f64) -> Vec<IconCell> {
    let (first, down, rows) = (built(height), built_rows(height), rows(height));
    let cell = |app: String, (col, row): (i32, i32)| IconCell { app, col, row };
    let built_in = BuiltInApp::ENTRIES.iter().zip(0..).map(|(b, i)| cell(b.id().to_string(), (i / down, i % down)));
    let of_ai = made.iter().zip(0..).map(|(app, i)| cell(app.clone(), (first + i / rows, i % rows)));
    let places: Vec<IconCell> = built_in.chain(of_ai).collect();
    let whole = |c: &&IconCell| c.col < across(width) && c.row < deep(c.col, height);
    let at = |c: &IconCell| (c.col, c.row);
    let mut stands: Vec<&IconCell> = Vec::new();
    for c in own.iter().rev().filter(whole).filter(|c| places.iter().any(|p| p.app == c.app)) {
        if stands.iter().all(|s| s.app != c.app && at(s) != at(c)) {
            stands.push(c);
        }
    }
    let kept = |app: &str| stands.iter().find(|c| c.app == app).copied();
    let put: Vec<(i32, i32)> = places.iter().filter_map(|p| kept(&p.app)).map(at).collect();
    let mut taken = put.clone();
    taken.extend(places.iter().filter(|p| kept(&p.app).is_none()).map(at));
    let mut stand = Vec::with_capacity(places.len());
    for place in places {
        if let Some(own) = kept(&place.app) {
            stand.push(own.clone());
        } else if put.contains(&at(&place)) {
            let mut every = (0..across(width)).flat_map(|col| (0..deep(col, height)).map(move |row| (col, row)));
            let free = every.find(|c| !taken.contains(c)).unwrap_or(at(&place));
            taken.push(free);
            stand.push(cell(place.app, free));
        } else {
            stand.push(place);
        }
    }
    stand
}
