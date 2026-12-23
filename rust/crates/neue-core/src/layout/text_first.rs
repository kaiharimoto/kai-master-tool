//! `core/layout/TextFirst.kt`: a card read beside the deck, its words measured first and its picture in what they leave.

/// `TextFirst.Fit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    /// The picture's height.
    pub art: i32,
    /// The size of the words, one of those offered.
    pub size: i32,
    /// Whether all of it is in the room.
    pub whole: bool,
}

/// `TextFirst.fit`: in `room` (none for no limit) with `fixed` of it spoken for, a picture between `art_min` and `art_max`
/// high, and the largest of `sizes` whose words, `text_height` high, leave the smallest picture its room.
///
/// # Panics
///
/// With no size offered, as Kotlin's throws.
#[must_use]
pub fn fit(
    room: Option<i32>,
    fixed: i32,
    art_min: i32,
    art_max: i32,
    sizes: &[i32],
    text_height: impl Fn(i32) -> i32,
) -> Fit {
    let (first, last) = (*sizes.first().expect("no text sizes"), *sizes.last().expect("no text sizes"));
    let most = art_max.max(0);
    let smallest = art_min.clamp(0, most);
    let Some(room) = room else { return Fit { art: most, size: first, whole: true } };
    for size in sizes {
        let spare = room.wrapping_sub(fixed).wrapping_sub(text_height(*size));
        if spare >= smallest {
            return Fit { art: spare.min(most), size: *size, whole: true };
        }
    }
    Fit { art: smallest, size: last, whole: false }
}

/// `TextFirst.steps`: the sizes from `normal` down to `floor`, one at a time; `normal` alone at the floor or under it.
#[must_use]
pub fn steps(normal: i32, floor: i32) -> Vec<i32> {
    if normal <= floor { vec![normal] } else { (floor..=normal).rev().collect() }
}
