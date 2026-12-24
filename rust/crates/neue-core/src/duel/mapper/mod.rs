//! `core/duel/mapper`: Gameplay Mapper (R4.3, R4.4). The moves its searches try ([`map_moves`]) and the order they are
//! tried in ([`map_search`]'s `MovePrior`); a board read two ways ([`board_read`]); a hand chosen to map
//! ([`map_deal`]), every end board it reaches ([`map_search`]) and the lines kept ([`map_line`]); many maps
//! ([`map_work`]) and many dealt hands ([`mapper`]); the board library ([`board_library`]) and what is chosen from it
//! ([`board_query`]); the library as a grid of elites ([`elite_archive`]); the starter table ([`starter_table`]) and the
//! exact odds of opening a starter ([`starter_odds`]); the stress tests ([`stress`]); and the words borrowed for them
//! ([`mapper_words`]); comparing two versions of a deck ([`compare`]); puzzles ([`puzzle`]); what the page shows
//! ([`mapper_view`]), what Ai is told ([`mapper_report`]) and a board taught as a line ([`mapper_lines`]); and a written
//! line followed card by card ([`line_follow`]). A deck's files ([`mapper_files`]), and a network trained to order its moves
//! ([`train`]) on the records its maps write ([`training_export`]).
//!
//! Parity lanes: `search-moves`, `search-value`, `mapper-run`, `mapper-library`, `mapper-stress`, `mapper-compare`,
//! `mapper-puzzle`, `mapper-view`, `line-follow`, `mapper-files`, `train-gate`, `train-words`, `train-prior`, `train-loop`.

pub mod board_library;
pub mod board_query;
pub mod board_read;
pub mod compare;
pub mod elite_archive;
pub mod line_follow;
pub mod map_deal;
pub mod map_line;
pub mod map_moves;
pub mod map_replay;
pub mod map_search;
pub mod map_work;
#[allow(clippy::module_inception)]
pub mod mapper;
pub mod mapper_files;
pub mod mapper_lines;
pub mod mapper_report;
pub mod mapper_view;
pub mod mapper_words;
pub mod puzzle;
pub mod starter_odds;
pub mod starter_table;
pub mod stress;
pub mod train;
pub mod training_export;
