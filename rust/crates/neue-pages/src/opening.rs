//! The gaps between the groups opening and closing (`DeckColumn.kt`, `crack`): out or put away, the deck is fitted anew at every frame with the
//! gaps that far open, over [`OPENS_MS`]. The cards have no groups any more once these are put away, so the pieces are kept as they
//! last were until the gaps are all but shut. At rest nothing here says anything: the deck is as it is with the groups out, or without.

use neue_core::layout::group_bands::BandLayout;
use neue_core::layout::group_pieces::PieceLayout;
use neue_core::model::deck::DeckSection;

use crate::motion::{self, Glide};

/// `NuMotion.SLOW`.
const OPENS_MS: i64 = 320;
/// Under this the deck is plain already.
pub(crate) const SHUT: f32 = 0.01;

/// How far open the gaps are, and what is between them while they close.
#[derive(Debug, Default)]
pub(crate) struct Opening {
    glide: Option<Glide>,
    bands: Option<BandLayout>,
    pieces: Vec<(DeckSection, PieceLayout)>,
}

impl Opening {
    /// The groups are `out`, or away: the gaps go there from where they are, and are there at once on a page just come to and where `still`.
    /// How far open they are now.
    pub(crate) fn aim(&mut self, out: bool, still: bool) -> f32 {
        let to = if out { 1.0 } else { 0.0 };
        let glide = self.glide.get_or_insert(Glide::still(to, OPENS_MS));
        if still || motion::still() {
            glide.snap(to);
        } else {
            glide.aim(to);
        }
        glide.at()
    }

    /// Whether they are on their way.
    pub(crate) fn moving(&self) -> bool {
        self.glide.is_some_and(|glide| glide.moving())
    }

    /// A frame at `time`. Whether they moved.
    pub(crate) fn step(&mut self, time: i64) -> bool {
        self.glide.as_mut().is_some_and(|glide| glide.step(time))
    }

    /// They are where they are going: for a page left.
    pub(crate) fn rest(&mut self) {
        *self = Opening::default();
    }

    fn closing(&self) -> bool {
        self.glide.is_some_and(|glide| glide.to() < 1.0 && glide.at() > SHUT)
    }

    /// The Main Deck's bands to draw it in: `live`, else those it closes on while it has as many `cards`.
    pub(crate) fn bands(&mut self, live: Option<BandLayout>, cards: usize) -> Option<BandLayout> {
        let kept = self.bands.take().filter(|kept| self.closing() && kept.row.len() == cards);
        self.bands = live.or(kept);
        self.bands.clone()
    }

    /// The pieces to draw `section` in, `live` those it has now: the ones it closes on while it has as many cards.
    pub(crate) fn pieces(&mut self, section: DeckSection, live: PieceLayout) -> PieceLayout {
        let at = self.pieces.iter().position(|(own, _)| *own == section);
        let kept = at.map(|at| self.pieces.swap_remove(at).1);
        let used = kept.filter(|kept| self.closing() && kept.piece.len() == live.piece.len()).unwrap_or(live);
        self.pieces.push((section, used.clone()));
        used
    }
}

#[cfg(test)]
mod tests {
    use neue_core::layout::group_pieces;

    use super::*;

    #[test]
    fn the_gaps_open_and_close_over_their_time_and_keep_their_pieces_until_they_are_shut() {
        let mut opening = Opening::default();
        assert!(
            (opening.aim(false, false)).abs() < f32::EPSILON && !opening.moving(),
            "a page just come to is as it is"
        );
        assert!(opening.aim(true, false).abs() < f32::EPSILON && opening.moving());
        assert!(opening.step(1_000) && opening.step(1_000 + OPENS_MS / 2));
        assert!((opening.aim(true, false) - motion::ease(0.5)).abs() < 1e-6);
        assert!(opening.step(1_000 + OPENS_MS) && !opening.moving() && !opening.step(5_000));
        assert!((opening.aim(true, false) - 1.0).abs() < f32::EPSILON);

        let of = |keys: [Option<&str>; 4]| group_pieces::of(&keys.map(|key| key.map(str::to_string)), 4);
        let (apart, plain) = (of([Some("a"), Some("a"), Some("b"), Some("b")]), of([None; 4]));
        assert_eq!(opening.pieces(DeckSection::Main, apart.clone()), apart);
        opening.aim(false, false);
        assert_eq!(opening.pieces(DeckSection::Main, plain.clone()), apart, "they close from where they were");
        assert_eq!(opening.pieces(DeckSection::Side, plain.clone()), plain, "each section its own");
        let five = group_pieces::of(&vec![None; 5], 4);
        assert_eq!(opening.pieces(DeckSection::Main, five.clone()), five, "a card came: they are no more what stands");
        opening.pieces(DeckSection::Main, apart.clone());
        opening.step(9_000);
        opening.step(9_000 + OPENS_MS);
        assert_eq!(opening.pieces(DeckSection::Main, plain.clone()), plain);

        assert!(
            (opening.aim(true, true) - 1.0).abs() < f32::EPSILON && !opening.moving(),
            "at once where nothing is to move"
        );
        opening.aim(false, false);
        opening.rest();
        assert!(opening.aim(false, false).abs() < f32::EPSILON && !opening.moving(), "and for a page left");
    }
}
