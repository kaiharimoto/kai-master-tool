//! `core/duel/coach`: a replay's decisions weighed by the app's own search from each seat's own view, what the reviews
//! come to, and what is learned from them. A review's kept document is [`review`].

pub mod ai_beside_you;
pub mod decisions;
pub mod judge;
pub mod misplay_drills;
pub mod misplay_lessons;
pub mod misplay_rate;
pub mod prior_print;
pub mod review;
pub mod review_words;
pub mod win_chance;
