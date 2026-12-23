//! `core/world/desk/DeskGrid.kt`: how far the desktop's icon columns reach.
//!
//! Parity lane: `world-geometry`.

use crate::ai::double_to_int;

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

/// `width(apps, height)`: how far the columns reach from the desktop's left edge.
#[must_use]
pub fn width(apps: i32, height: f64) -> f64 {
    let cols = columns(apps, rows(height));
    INSET + TILE_W * f64::from(cols) + GAP * f64::from(cols - 1)
}

/// `area(area, apps)`: `area` with its icon columns measured for `apps` apps.
#[must_use]
pub fn area(area: &DeskArea, apps: i32) -> DeskArea {
    DeskArea { icon_columns: width(apps, area.full.h), ..*area }
}
