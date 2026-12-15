//! How the builder's page is shared between the pool, the deck and the side column, ported from
//! `core/layout/PaneBudget.kt`: margins of 24, modules of 104 with gutters of 16, panes 32 apart. The deck keeps
//! [`DECK_FLOOR`]; below it the panes give way, a step at a time, each only while the deck still needs it.
//!
//! Parity lane: `panes`.

use crate::layout::{at_least, at_most};

/// `PaneBudget.MARGIN`.
pub const MARGIN: i32 = 24;
/// `PaneBudget.PANE_GAP`.
pub const PANE_GAP: i32 = 32;
/// `PaneBudget.DECK_FLOOR`: the least the deck keeps beside the panes.
pub const DECK_FLOOR: i32 = 520;
/// `PaneBudget.ROW`: the deck's row over it on the desk, a line and a gap.
pub const ROW: i32 = 24 + 8;
/// `PaneBudget.TOUCH_ROW`: the same on a tablet, a touch row and a gap.
pub const TOUCH_ROW: i32 = 48 + 8;
/// `PaneBudget.FOOT`: paper kept under the deck's last section.
pub const FOOT: i32 = 24;
/// `PaneBudget.TOUCH_RAIL`.
pub const TOUCH_RAIL: f32 = 56.0;
/// `PaneBudget.RULE`.
pub const RULE: f32 = 7.0;
/// `PaneBudget.PHONE_POOL_SHARE`: a phone lying down gives the pool this share of the width.
pub const PHONE_POOL_SHARE: f32 = 0.4;
/// `PaneBudget.PHONE_POOL_MIN`: and at least this.
pub const PHONE_POOL_MIN: f32 = 240.0;
/// `PaneBudget.PHONE_DECK_MIN`: the least a phone's deck keeps.
pub const PHONE_DECK_MIN: f32 = 280.0;
/// `PaneBudget.PHONE_MARGIN`.
pub const PHONE_MARGIN: i32 = 16;
/// `PaneBudget.PHONE_BAR`.
pub const PHONE_BAR: i32 = 48;
/// `PaneBudget.PHONE_TABS`.
pub const PHONE_TABS: i32 = 56;

/// `PaneBudget.modules(n)`: a pane of `n` modules, `120n − 16`.
#[must_use]
pub const fn modules(n: i32) -> i32 {
    n.wrapping_mul(120).wrapping_sub(16)
}

/// `PaneBudget.POOL`.
pub const POOL: i32 = modules(3);
/// `PaneBudget.POOL_NARROW`.
pub const POOL_NARROW: i32 = modules(2);
/// `PaneBudget.COLUMN`.
pub const COLUMN: i32 = modules(3);
/// `PaneBudget.AI`.
pub const AI: i32 = modules(4);
/// `PaneBudget.AI_NARROW`.
pub const AI_NARROW: i32 = modules(3);
/// `PaneBudget.GROUPS_ALONE`.
pub const GROUPS_ALONE: i32 = modules(2);

/// `PaneBudget.Holds`: what the side column holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// Groups on top and the card being read under it.
    GroupsAndCard,
    /// Groups alone, the card part given up to the deck's floor.
    Groups,
    /// The card alone: groups off.
    Card,
    /// Ai, docked, in place of both parts.
    Ai,
    /// Nothing: the person hid it.
    None,
}

impl Holds {
    /// `name`: the value's Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Holds::GroupsAndCard => "GROUPS_AND_CARD",
            Holds::Groups => "GROUPS",
            Holds::Card => "CARD",
            Holds::Ai => "AI",
            Holds::None => "NONE",
        }
    }
}

/// `PaneBudget.Panes`: the page shared out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Panes {
    /// The pool's width beside the deck; zero when hidden or a layer.
    pub pool: i32,
    /// The width hid the pool: it comes out over the deck as a layer when asked for.
    pub pool_layer: bool,
    /// The side column's width beside the deck; zero when hidden or a layer.
    pub column: i32,
    /// The width hid the column.
    pub column_layer: bool,
    /// What the column holds.
    pub holds: Holds,
    /// The deck's box: its width between the panes.
    pub deck: i32,
    /// And its height under its row and over the foot.
    pub deck_height: i32,
    /// The last step the width took, 0 to 4.
    pub step: i32,
}

impl Panes {
    /// `poolLayerWidth`: how wide the pool stands as a layer.
    #[must_use]
    pub fn pool_layer_width(&self) -> i32 {
        POOL
    }

    /// `columnLayerWidth`: how wide the column stands as a layer.
    #[must_use]
    pub fn column_layer_width(&self) -> i32 {
        if self.holds == Holds::Ai { AI } else { COLUMN }
    }
}

/// What the person has chosen of the page, as [`solve`] reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Kotlin's parameters, each read alone.
pub struct Choices {
    /// A finger's page.
    pub touch: bool,
    /// The builder's Groups.
    pub groups_on: bool,
    /// Ai in the column.
    pub ai_docked: bool,
    /// The person's own Hide of the pool.
    pub pool_hidden: bool,
    /// And of the column.
    pub column_hidden: bool,
}

/// `PaneBudget.solve`: the panes for a page `width` × `height` dp, under its bar.
#[must_use]
pub fn solve(width: i32, height: i32, choices: Choices) -> Panes {
    let mut holds = if choices.ai_docked {
        Holds::Ai
    } else if choices.column_hidden {
        Holds::None
    } else if choices.groups_on {
        Holds::GroupsAndCard
    } else {
        Holds::Card
    };
    let mut pool = if choices.pool_hidden { 0 } else { POOL };
    let mut column = match holds {
        Holds::Ai => AI,
        Holds::None => 0,
        _ => COLUMN,
    };
    let mut pool_layer = false;
    let mut column_layer = false;
    let mut step = 0;
    let deck = |pool: i32, column: i32| {
        width
            .wrapping_sub(2 * MARGIN)
            .wrapping_sub(pool)
            .wrapping_sub(column)
            .wrapping_sub(PANE_GAP * (i32::from(pool > 0) + i32::from(column > 0)))
    };
    if deck(pool, column) < DECK_FLOOR && pool == POOL {
        pool = POOL_NARROW;
        step = 1;
    }
    if deck(pool, column) < DECK_FLOOR {
        match holds {
            Holds::Ai => {
                if column == AI {
                    column = AI_NARROW;
                    step = 2;
                }
            }
            Holds::GroupsAndCard => {
                holds = Holds::Groups;
                column = GROUPS_ALONE;
                step = 2;
            }
            _ => {}
        }
    }
    if deck(pool, column) < DECK_FLOOR && pool > 0 {
        pool = 0;
        pool_layer = true;
        step = 3;
    }
    if deck(pool, column) < DECK_FLOOR && column > 0 {
        column = 0;
        column_layer = true;
        step = 4;
    }
    let deck_height = height.wrapping_sub(if choices.touch { TOUCH_ROW } else { ROW }).wrapping_sub(FOOT);
    Panes {
        pool,
        pool_layer,
        column,
        column_layer,
        holds,
        deck: deck(pool, column).max(0),
        deck_height: deck_height.max(0),
        step,
    }
}

/// `PaneBudget.PhonePanes`: a phone lying down, the index strip, the pool and the deck.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhonePanes {
    /// The index strip.
    pub rail: f32,
    /// The pool.
    pub pool: f32,
    /// The deck.
    pub deck: f32,
}

/// `PaneBudget.phone`: the index strip, the pool at [`PHONE_POOL_SHARE`] of the width, and the deck the rest; the pool
/// gives way before the deck falls under [`PHONE_DECK_MIN`].
#[must_use]
pub fn phone(window: f32, rail_out: bool, pool_visible: bool) -> PhonePanes {
    let rail = if rail_out { TOUCH_RAIL } else { 0.0 };
    let room = at_least(window - rail, 0.0);
    let pool = if pool_visible {
        at_most(at_least(room * PHONE_POOL_SHARE, PHONE_POOL_MIN), at_least(room - RULE - PHONE_DECK_MIN, 0.0))
    } else {
        0.0
    };
    let deck = at_least(room - pool - (if pool > 0.0 { RULE } else { 0.0 }), 0.0);
    PhonePanes { rail, pool, deck }
}

/// `PaneBudget.TallPanes`: the deck of a phone upright.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TallPanes {
    /// Its width.
    pub deck: i32,
    /// Its height.
    pub deck_height: i32,
}

/// `PaneBudget.tall`: the deck of a phone upright `width` × `height` dp, the width less two margins of 16, held to half
/// the height its row leaves.
#[must_use]
pub fn tall(width: i32, height: i32) -> TallPanes {
    TallPanes {
        deck: width.wrapping_sub(2 * PHONE_MARGIN),
        deck_height: height.wrapping_sub(PHONE_BAR).wrapping_sub(ROW).wrapping_sub(PHONE_TABS) / 2,
    }
}
