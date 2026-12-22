//! `core/duel/text`: the duel's words. Only a seat's name and a lock's span are here, which the physics' refusals and
//! the tally say, and a card's coordinate, which the app's own players type their moves with (R4.3); the command
//! line, the reading of the notation and the log's sentences are a later slice; what the help says of them is here already.

pub mod command_help;
pub mod notation;
pub mod words;
