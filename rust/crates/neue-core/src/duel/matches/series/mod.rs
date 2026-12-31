//! `core/duel/match/series`: versions of a deck, or of a player, measured in matches the app plays by itself. One best of
//! three ([`match_series`]), two versions of a deck over a field on the same seeds ([`series_compare`]), two players on
//! the person's own deck ([`player_series`]) and what that run left ([`playbook_series_record`]), and what a deck's playbook
//! was against what a night made of it ([`nights`]), played while the computer has room ([`night_rest`]).
//!
//! **Both versions are dealt the same hands**, seed by seed and opener by opener. A simulated game is a [`SeriesMatch`],
//! never a duel's record: nothing counts it as the person's.
//!
//! [`SeriesMatch`]: match_series::SeriesMatch

pub mod match_series;
pub mod night_rest;
pub mod nights;
pub mod playbook_series_record;
pub mod player_series;
pub mod series_compare;
