//! `core/ai/chessy/ChessyCrew.kt`: her copies, which blink in beside what a tool works on: which named spot each tool points
//! at, where a copy stands beside its target, and how long each lives.
//!
//! Parity lane: `chessy-crew`.

use crate::json::Object;
use crate::kotlin::floats::{coerce, max, min};
use crate::kotlin::lowercase;
use crate::present::long_to_float;

/// `ChessyPoint`'s spots, which the app names so a tool's target and the screen agree on a word: the deck.
pub const DECK: &str = "deck";
/// The pool.
pub const POOL: &str = "pool";
/// The inspector.
pub const INSPECTOR: &str = "inspector";
/// The Groups button.
pub const GROUPS: &str = "groups";
/// Undo.
pub const UNDO: &str = "undo";
/// Import.
pub const IMPORT: &str = "import";
/// Export.
pub const EXPORT: &str = "export";
/// The bar.
pub const BAR: &str = "bar";

/// `ChessyPoint.page`: a page's place on the index rail: `page.decks`, `page.format` ….
#[must_use]
pub fn page(id: &str) -> String {
    format!("page.{id}")
}

/// `ChessyPoint.spotsFor`: where `tool` points, best first. None where the tool's work has no place on screen.
#[must_use]
pub fn spots_for(tool: &str, input: Option<&Object>) -> Vec<String> {
    let (spots, pages): (&[&str], &[&str]) = match tool {
        "search_cards" | "show_in_pool" | "resolve_cards" => (&[POOL], &["builder"]),
        "card_info" => (&[INSPECTOR, POOL], &["builder"]),
        "edit_deck" | "new_deck" | "open_deck" | "rename_deck" | "save_deck" | "validate_deck" | "get_deck" => {
            (&[DECK], &["builder"])
        }
        "set_groups" => (&[GROUPS, DECK], &["builder"]),
        "undo" => (&[UNDO, DECK], &[]),
        "import_deck" => (&[IMPORT], &["decks"]),
        "export_deck" => (&[EXPORT], &["decks"]),
        "list_decks" | "delete_deck" => (&[], &["decks"]),
        "list_webs" | "get_web" | "create_web" | "add_deck_to_web" | "set_web_entry" | "set_web_notes"
        | "remove_from_web" | "delete_web" => (&[], &["format"]),
        "get_siding" | "set_siding_plan" => (&[], &["siding", "format"]),
        "present_state" | "present_edit" | "present_view" => (&[], &["present"]),
        "navigate" => {
            // JSON's null is a value to Kotlin here, and its word is "null".
            let page_of = |e: &crate::json::Element| match e {
                crate::json::Element::Null => Some("null".to_string()),
                other => other.content().map(lowercase),
            };
            return input.and_then(|i| i.get("page")).and_then(page_of).map(|p| page(&p)).into_iter().collect();
        }
        "set_setting" | "get_settings" => return vec![page("settings"), BAR.to_string()],
        "run_action" => (&[BAR], &[]),
        _ => (&[], &[]),
    };
    spots.iter().map(ToString::to_string).chain(pages.iter().map(|p| page(p))).collect()
}

/// `Box`: a box on the window, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Rect {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

impl Rect {
    /// `w`.
    #[must_use]
    pub fn w(&self) -> f32 {
        self.r - self.l
    }

    /// `h`.
    #[must_use]
    pub fn h(&self) -> f32 {
        self.b - self.t
    }

    /// `cx`.
    #[must_use]
    pub fn cx(&self) -> f32 {
        (self.l + self.r) / 2.0
    }

    /// `cy`.
    #[must_use]
    pub fn cy(&self) -> f32 {
        (self.t + self.b) / 2.0
    }

    /// `overlaps`.
    #[must_use]
    pub fn overlaps(&self, o: &Self) -> bool {
        self.l < o.r && o.l < self.r && self.t < o.b && o.t < self.b
    }

    /// `grown`.
    #[must_use]
    pub fn grown(&self, d: f32) -> Self {
        Self { l: self.l - d, t: self.t - d, r: self.r + d, b: self.b + d }
    }
}

/// `Side`: which side of its target a copy stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Side {
    Right,
    Left,
    Below,
    Above,
    Over,
}

/// `Placed`: where a copy stands (the square she is drawn in) and the side of her target she took.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Placed {
    pub at: Rect,
    pub side: Side,
}

/// `ChessyPlace.place`: a square of `size` beside `target`, `gap` clear of it, inside `window`, overlapping none of `taken`
/// where it can: the side with the most room first. A target that fills the window gets her over its corner instead.
#[must_use]
pub fn place(target: &Rect, window: &Rect, size: f32, gap: f32, taken: &[Rect]) -> Placed {
    let fit = |x: f32, y: f32| {
        let l = coerce(x, window.l, max(window.l, window.r - size));
        let t = coerce(y, window.t, max(window.t, window.b - size));
        Rect { l, t, r: l + size, b: t + size }
    };
    let across = target.cx() - size / 2.0;
    let down = target.cy() - size / 2.0;
    let mut sides = [
        (Side::Right, window.r - target.r, fit(target.r + gap, down)),
        (Side::Left, target.l - window.l, fit(target.l - gap - size, down)),
        (Side::Below, window.b - target.b, fit(across, target.b + gap)),
        (Side::Above, target.t - window.t, fit(across, target.t - gap - size)),
    ];
    sides.sort_by(|a, b| crate::layout::compare(b.1, a.1));
    let clear = sides
        .iter()
        .find(|(_, room, at)| *room >= size + gap && !taken.iter().any(|o| o.overlaps(at)) && !at.overlaps(target));
    if let Some((side, _, at)) = clear {
        return Placed { at: *at, side: *side };
    }
    // inside the target's top-right corner, stepped down past copies already there
    let mut y = target.t + gap;
    let mut over = fit(target.r - gap - size, y);
    while taken.iter().any(|o| o.overlaps(&over)) && y + size < min(target.b, window.b) {
        y += size / 2.0;
        over = fit(target.r - gap - size, y);
    }
    Placed { at: over, side: Side::Over }
}

/// `ChessyCrewPlan.MAX`: copies at once; the oldest blinks out first.
pub const MAX: i32 = 3;
/// How long a copy stays after its tool finished, so its last words can be read.
pub const LINGER_MS: i64 = 3500;
/// How long it takes to blink in or out.
pub const BLINK_MS: i64 = 220;

/// `ChessyCrewPlan.shown`: how much of a copy shows at `now`: 0 to 1 in as she arrives, 1 to 0 as she leaves.
#[must_use]
pub fn shown(now: i64, came: i64, goes: Option<i64>) -> f32 {
    let share = |ms: i64| coerce(long_to_float(ms) / long_to_float(BLINK_MS), 0.0, 1.0);
    min(share(now.wrapping_sub(came)), goes.map_or(1.0, |goes| share(goes.wrapping_sub(now))))
}

/// `ChessyCrewPlan.blinking`: whether a copy is blinking in or out at `now`.
#[must_use]
pub fn blinking(now: i64, came: i64, goes: Option<i64>) -> bool {
    now.wrapping_sub(came) < BLINK_MS || goes.is_some_and(|goes| now >= goes.wrapping_sub(BLINK_MS) && now < goes)
}

/// `ChessyCrewPlan.nextBlink`: how long from `now` until a copy next starts to blink, or none when nothing is due until its
/// work is done. Only the time it goes with `leaving_only`.
#[must_use]
pub fn next_blink(now: i64, came: i64, goes: Option<i64>, leaving_only: bool) -> Option<i64> {
    if leaving_only {
        return goes.map(|goes| goes.wrapping_sub(now).max(0));
    }
    if came > now {
        return Some(came.wrapping_sub(now));
    }
    goes.map(|goes| goes.wrapping_sub(BLINK_MS).wrapping_sub(now).max(0))
}

/// `ChessyCrewPlan.leaves`: when a copy whose tool finished at `done` leaves.
#[must_use]
pub fn leaves(done: i64) -> i64 {
    done.wrapping_add(LINGER_MS)
}
