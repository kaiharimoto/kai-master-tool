//! `core/duel/dice`: as much of the dice as the duel's log stores and stamps. A die's or a coin's throw ([`toss::Toss`])
//! and the opening roll's ([`throw::DiceThrow`]) are written into the log, and a throw made by no hand is made from
//! the stamped randomness ([`crate::duel::rules::DuelRandom::stamp`]). The simulation that plays a throw out
//! (`DiceSim`, `DiceStage`, `DieFaces`, `DiceRuns`) is the page's, a later slice; only its constants are here.

pub mod math;
pub mod sim;
pub mod throw;
pub mod toss;
