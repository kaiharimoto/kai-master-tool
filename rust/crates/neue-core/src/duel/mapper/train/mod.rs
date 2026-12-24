//! `core/duel/mapper/train`: training a network that orders the Mapper's moves, on the person's own computer. What it is
//! trained with ([`trainer_link`], [`hardware_plan`]) and on ([`super::training_export`]), how it is asked
//! ([`net_prior`]), the hands no round ever sees ([`gate_set`]) and what must be passed on them ([`train_gate`]), every
//! network made ([`train_ladder`]), the loop that puts them together ([`train_loop`]), and all of it in words
//! ([`train_words`]). The trainer's process, the network's runtime and the folder are interfaces the app fills
//! ([`trainer`]).
//!
//! Parity lanes: `train-gate`, `train-words`, `train-prior`, `train-loop`, and `mapper-run`, `mapper-compare` for the interval.

pub mod gate_set;
pub mod hardware_plan;
pub mod net_prior;
pub mod train_gate;
pub mod train_ladder;
pub mod train_loop;
pub mod train_words;
pub mod trainer;
pub mod trainer_link;
