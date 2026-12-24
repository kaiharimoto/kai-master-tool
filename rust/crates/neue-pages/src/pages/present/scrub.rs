//! An amount dragged by its figure (`Amount`'s `detectHorizontalDragGestures`): the figure's width is all of it, only what is
//! across counts, and what it took to be a drag at all is no part of it.

use crate::desk::{Button, Input};
use crate::fingers::{FingerPhase, SLOP_DP};
use crate::shell::Drawn;

/// How far a mouse goes before it drags, dp.
const MOUSE_STRAY: f32 = 0.125;

/// A hand on a figure.
pub(super) struct Scrub {
    /// The figure's press.
    pub name: String,
    /// Whose finger, none for the mouse.
    finger: Option<i32>,
    from: f32,
    /// The slop it went past, its way, and the amount there was then.
    begun: Option<(f32, f32)>,
}

/// What an input was to a figure.
pub(super) enum Scrubbed {
    /// It was for something else.
    Nothing,
    /// The hand is on it, and nothing changed.
    Held,
    /// So much is to be put.
    To(f32),
}

/// `input` as a hand on a figure whose press `is` one; `amount` says what is under a press now and from end to end.
pub(super) fn follow(
    scrub: &mut Option<Scrub>,
    drawn: &Drawn<'_>,
    input: Input<'_>,
    is: impl Fn(&str) -> bool,
    amount: impl Fn(&str) -> Option<(f32, f32)>,
) -> Scrubbed {
    let ((x, y), phase, finger) = match input {
        Input::Pressed(x, y, Button::Primary, _) => ((x, y), FingerPhase::Down, None),
        Input::Moved(x, y) => ((x, y), FingerPhase::Moved, None),
        Input::Released(x, y, _) => ((x, y), FingerPhase::Up, None),
        Input::Finger(finger) => ((finger.x, finger.y), finger.phase, Some(finger.id)),
        _ => return Scrubbed::Nothing,
    };
    let Some(held) = scrub else {
        let on = drawn.placed.pressed(x, y).filter(|(press, _)| phase == FingerPhase::Down && press.handed);
        let Some((press, _)) = on.filter(|(press, _)| is(&press.name)) else { return Scrubbed::Nothing };
        *scrub = Some(Scrub { name: press.name.clone(), finger, from: x, begun: None });
        return Scrubbed::Held;
    };
    if held.finger != finger {
        return Scrubbed::Held;
    }
    if phase != FingerPhase::Moved {
        *scrub = None;
        return Scrubbed::Held;
    }
    let Some(((now, span), r)) = amount(&held.name).zip(drawn.placed.press_at(&held.name)) else {
        return Scrubbed::Held;
    };
    let gone = x - held.from;
    let slop = if finger.is_some() { SLOP_DP } else { MOUSE_STRAY } * drawn.density;
    if held.begun.is_none() && gone.abs() > slop {
        held.begun = Some((slop.copysign(gone), now));
    }
    match held.begun {
        Some((slop, was)) => Scrubbed::To(was + (gone - slop) / (r[2] - r[0]).max(1.0) * span),
        None => Scrubbed::Held,
    }
}
