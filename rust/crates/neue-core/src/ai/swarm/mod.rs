//! `core/ai/swarm`: Heavy Swarm (R6.5b), a standing study of a deck and its field, and all of it that is decided without a
//! model. A campaign ([`campaign`]) is its log's fold ([`campaign_log`]); what its loop does next is [`campaign_decisions`],
//! on whose connection [`failover`], and where its work goes [`rate`], from the board ([`gap_board`]), the planner's
//! proposals as code admits them ([`plan_admit`]) and the person's marks ([`steer`]).
//!
//! What a unit writes is a draft, and no store holds it before a Keep ([`keep`]): the code gates first, whose refusal is
//! final, then the advisor, whose unread answer is a Hold. What measures the study is [`measure`], and nothing that chooses
//! work reads it.
//!
//! What it shows: the regional view and the progress chapter ([`regional_view`], [`progress_chapter`]), put in the deck's
//! book by [`swarm_book`], and the phone's feed ([`swarm_feed`]). The rest is the start card's orders ([`start_orders`]),
//! the field's effects ([`effects_plan`]), what is checked again and when ([`swarm_recheck`], [`check_backoff`]) and where
//! it is kept ([`swarm_paths`]).
//!
//! The amount a day at which a campaign stops, where the person set one, is [`day_stop`]. Running a unit is R6.7's.

pub mod brief;
pub mod campaign;
pub mod campaign_decisions;
pub mod campaign_log;
pub mod check_backoff;
pub mod day_stop;
pub mod effects_plan;
pub mod failover;
pub mod gap_board;
pub mod keep;
pub mod measure;
pub mod plan_admit;
pub mod progress_chapter;
pub mod rate;
pub mod regional_view;
pub mod rests;
pub mod start_orders;
pub mod steer;
pub mod swarm_book;
pub mod swarm_feed;
pub mod swarm_paths;
pub mod swarm_recheck;
