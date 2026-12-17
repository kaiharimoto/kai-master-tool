//! `core/duel/mapper/compare`: two versions of a deck compared on the same hands (R4.4). The paired counts and their
//! arithmetic ([`paired`]), the comparison with its guard and its cache ([`version_compare`]), a card's worth without
//! it ([`ablation`]), what of a deck the engine plays ([`deck_coverage`]), the field's interruptions in the other
//! seat's hand ([`field_hold`]), and the ratios searched ([`ratio_search`]). The words of the page (`CompareWords`)
//! are R7's.
//!
//! Parity lane: `mapper-compare`.

pub mod ablation;
pub mod deck_coverage;
pub mod field_hold;
pub mod paired;
pub mod ratio_search;
pub mod version_compare;
