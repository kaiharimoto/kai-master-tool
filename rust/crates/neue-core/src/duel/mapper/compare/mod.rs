//! `core/duel/mapper/compare`: two versions of a deck compared on the same hands (R4.4). The paired counts and their
//! arithmetic ([`paired`]), the comparison with its guard and its cache ([`version_compare`]), a card's worth without
//! it ([`ablation`]), what of a deck the engine plays ([`deck_coverage`]), the field's interruptions in the other
//! seat's hand ([`field_hold`]), the ratios searched ([`ratio_search`]), and all of it in words ([`compare_words`]).
//!
//! Parity lanes: `mapper-compare`, `mapper-files`.

pub mod ablation;
pub mod compare_words;
pub mod deck_coverage;
pub mod field_hold;
pub mod paired;
pub mod ratio_search;
pub mod version_compare;
