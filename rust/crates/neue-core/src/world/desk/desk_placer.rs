//! `core/world/desk/DeskPlacer.kt`: where a window opens, at its app's comfort size in the next cascade slot.
//!
//! Parity lane: `world-geometry`.

use crate::duel::Thrown;

use super::app_ref::AppRef;
use super::geometry::{DeskArea, DeskRect, DeskSize, at_least, at_most};

/// `DeskPlacer.MIN`: the smallest a window may be.
pub const MIN: DeskSize = DeskSize::new(320.0, 200.0);
/// `DeskPlacer.APP_MIN`: a made app's size is held to this,
pub const APP_MIN: DeskSize = DeskSize::new(320.0, 240.0);
/// `DeskPlacer.APP_MAX`: and to this.
pub const APP_MAX: DeskSize = DeskSize::new(1200.0, 900.0);
/// `DeskPlacer.CASCADE`.
pub const CASCADE: f64 = 32.0;
/// `DeskPlacer.INSET`.
pub const INSET: f64 = 24.0;
/// `DeskPlacer.SLOTS`.
pub const SLOTS: i32 = 8;

/// `comfort(app, work, manifest)`: the size `app` opens at on `work`.
#[must_use]
pub fn comfort(app: &AppRef, work: &DeskRect, manifest: Option<DeskSize>) -> DeskSize {
    let raw = match app {
        AppRef::BuiltIn(kind) => {
            let (w, h) = kind.comfort();
            DeskSize::new(w * work.w, h * work.h)
        }
        AppRef::Made(_) => {
            let m = manifest.unwrap_or(DeskSize::new(480.0, 360.0));
            DeskSize::new(at_most(at_least(m.w, APP_MIN.w), APP_MAX.w), at_most(at_least(m.h, APP_MIN.h), APP_MAX.h))
        }
    };
    DeskSize::new(at_most(at_least(raw.w, MIN.w), work.w), at_most(at_least(raw.h, MIN.h), work.h))
}

/// `place(app, area, cascade, manifest)`: where the `cascade`th window to open stands.
///
/// # Errors
///
/// A desktop with a width below nought, or a rounding left the window wider than it.
pub fn place(app: &AppRef, area: &DeskArea, cascade: i32, manifest: Option<DeskSize>) -> Result<DeskRect, Thrown> {
    let work = area.work()?;
    let size = comfort(app, &work, manifest);
    let slot = f64::from((cascade % SLOTS).max(0)) * CASCADE;
    DeskRect::new(work.x + INSET + slot, work.y + INSET + slot, size.w, size.h).inside(&work, MIN)
}
