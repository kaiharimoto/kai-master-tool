//! `core/shootout/model`: what the shootout's fit reads and what it answers (Phase S §2).
//!
//! - [`trial`]: the strata, the five answers, and a trial.
//! - [`hand`]: a hand as copies per card, and a deck likewise, dealt as a real shuffle would.
//! - [`decks`]: the decks of each stratum, and a pool of hands dealt from them.
//! - [`model_spec`]: what one model holds, its priors and where each parameter sits.
//! - [`hand_value`]: a hand's value, linear in the parameters.
//! - [`prior`], [`likelihood`] and [`posterior`]: the log posterior, its gradient and its curvature.
//! - [`fitter`]: Newton's method to the mode, the judges' noise beside it, and Laplace's ranges.
//! - [`ratings`], [`reporter`] and [`hand_rates`]: the numbers a person is shown.

pub mod decks;
pub mod fitter;
pub mod hand;
pub mod hand_rates;
pub mod hand_value;
pub mod likelihood;
pub mod model_spec;
pub mod posterior;
pub mod prior;
pub mod ratings;
pub mod reporter;
pub mod trial;
