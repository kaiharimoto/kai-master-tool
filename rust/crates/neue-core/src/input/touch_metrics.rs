//! The sizes a finger needs of the chrome outside the deck, in dp: ported from `core/input/TouchMetrics.kt`.
//!
//! The kit reads them when the window is a touch screen first. None of them is the deck's: the lens row over the deck
//! keeps its 28.
//!
//! Parity lane: `touch-metrics`.

/// `MIN_PITCH`: the least distance between the centres of two packed targets, a finger's pad.
pub const MIN_PITCH: i32 = 44;
/// `CHIP`: a chip or a list tag.
pub const CHIP: i32 = 32;
/// `CHIP_GAP`: the gap between chips, both ways.
pub const CHIP_GAP: i32 = 12;
/// `CHIP_PAD`: a chip's padding.
pub const CHIP_PAD: i32 = 14;
/// `LINK`: a link that acts, boxed to this height.
pub const LINK: i32 = 32;
/// `MENU_ROW`: a menu row, the hairline between them included.
pub const MENU_ROW: i32 = 44;
/// `SEGMENT`: a small segmented control outside the deck.
pub const SEGMENT: i32 = 36;
/// `ICON`: an icon button that stands alone in a row.
pub const ICON: i32 = 40;
/// `SETTING_ROW`: a switch row in Settings, the whole row one target.
pub const SETTING_ROW: i32 = 48;
