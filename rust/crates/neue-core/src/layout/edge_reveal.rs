//! The window's hidden bars and when they come out, ported from `core/layout/EdgeReveal.kt`: the index rail on the left
//! always, and in immersive mode the title bar along the top and the builder's footer along the bottom.
//!
//! A bar comes out when the pointer reaches the window's edge, over the page rather than pushing it, and goes back
//! only once the pointer is clear of it by [`SLACK`]. All lengths are in the window's pixels.
//!
//! Parity lane: `panes`.

/// `Revealed`: which folded-away bars of the window are showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Revealed {
    /// The index rail.
    pub left: bool,
    /// The title bar and the builder's header, in immersive mode.
    pub top: bool,
    /// The builder's footer, in immersive mode.
    pub bottom: bool,
}

impl Revealed {
    /// `Revealed.NONE`: every bar folded.
    pub const NONE: Revealed = Revealed { left: false, top: false, bottom: false };
}

/// `EdgeReveal.EDGE`: how close to an edge counts as reaching for it.
pub const EDGE: f32 = 8.0;

/// `EdgeReveal.SLACK`: how far past a shown bar the pointer may wander before it folds away.
pub const SLACK: f32 = 24.0;

/// The window and its bars, as [`next`] reads them: the window's height and each bar's size when shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bars {
    /// The window's height.
    pub height: f32,
    /// The rail's width.
    pub rail_width: f32,
    /// The top bars' height.
    pub top_height: f32,
    /// The footer's height.
    pub bottom_height: f32,
}

/// `EdgeReveal.next`: the next state, given where the pointer is (`None` when it has left the window, as Kotlin's
/// null `x` or `y`).
///
/// `hold_top` keeps the top bars out, once out, whatever the pointer does; `suppress` stops anything new coming out.
#[must_use]
pub fn next(
    current: Revealed,
    pointer: (Option<f32>, Option<f32>),
    bars: Bars,
    immersive: bool,
    hold_top: bool,
    suppress: bool,
) -> Revealed {
    let (Some(x), Some(y)) = pointer else {
        // Out of the window: keep what was out, except that nothing new appears.
        return Revealed { top: immersive && current.top, bottom: immersive && current.bottom, ..current };
    };
    let left = if current.left {
        x <= bars.rail_width + SLACK
    } else if suppress {
        false
    } else {
        x <= EDGE
    };
    let top = immersive
        && if hold_top && current.top {
            true
        } else if current.top {
            y <= bars.top_height + SLACK
        } else if suppress {
            false
        } else {
            y <= EDGE
        };
    let bottom = immersive
        && if current.bottom {
            y >= bars.height - bars.bottom_height - SLACK
        } else if suppress {
            false
        } else {
            y >= bars.height - EDGE
        };
    Revealed { left, top, bottom }
}

/// The strips a finger taps to bring the bars out, and the bars' own sizes, as [`on_tap`] reads them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strips {
    /// The strip of paper along the top that brings the title bar out.
    pub top_strip: f32,
    /// The gutter down the left that brings the index out.
    pub left_strip: f32,
    /// The top bars' height, once out.
    pub top_height: f32,
    /// The rail's width, once out.
    pub rail_width: f32,
}

/// `EdgeReveal.onTap`: a finger's way to the bars. In immersive a tap on the top strip brings the title bar out and
/// one in the left gutter the index; a tap inside a bar that is out leaves it, and anywhere else folds both.
#[must_use]
pub fn on_tap(current: Revealed, x: f32, y: f32, strips: Strips, immersive: bool) -> Revealed {
    if !immersive {
        return current;
    }
    if (current.top && y <= strips.top_height) || (current.left && x <= strips.rail_width) {
        current
    } else if y <= strips.top_strip {
        Revealed { top: true, ..Revealed::NONE }
    } else if x <= strips.left_strip {
        Revealed { left: true, ..Revealed::NONE }
    } else {
        Revealed::NONE
    }
}
