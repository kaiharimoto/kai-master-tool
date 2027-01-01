//! `core/ai/crew`: Ai's crews (R6.5a), agents a conversation starts to work at once, and all that decides their work
//! without a model. The supervisor is code ([`crew_engine`]): it holds a crew to its limits ([`crew_rules`]), its profile
//! ([`run_profile`], read off the start dialog by [`crew_form`]) and its budget ([`crew_budget`], by [`crew_clock`]), and
//! writes everything that happens in an append-only log ([`crew_log`]), of which its state is a fold ([`crew_fold`]).
//!
//! What a task may write is claimed ([`claim_board`], [`claims`], [`study_claims`]) within the crew's scope
//! ([`claim_scope`], [`scope_targets`]) and waits in a review ([`crew_review`]); what read outside the app is tainted
//! ([`taint`], [`unwatched`]), and so is who reads what it wrote while that waits ([`knowledge_reach`]), on another device too ([`waits_elsewhere`]). The rest is who an agent is ([`agent_role`]) and on what model ([`routes`]), what it is told
//! ([`consult_brief`], [`crew_carry_on`]), what is said of how it ended ([`crew_ends`], [`crew_failure`],
//! [`assumptions`]), what is kept of it ([`crew_history`], and one line once it is old: [`crew_clearing`]), and the crews that start by themselves ([`schedules`]).
//!
//! Running an agent is R6.7's: the engine is handed what runs.

pub mod agent_role;
pub mod assumptions;
pub mod claim_board;
pub mod claim_scope;
pub mod claims;
pub mod consult_brief;
pub mod crew_awake;
pub mod crew_budget;
pub mod crew_carry_on;
pub mod crew_clearing;
pub mod crew_clock;
pub mod crew_ends;
pub mod crew_engine;
pub mod crew_failure;
pub mod crew_fold;
pub mod crew_form;
pub mod crew_history;
pub mod crew_log;
pub mod crew_reading;
pub mod crew_review;
pub mod crew_rules;
pub mod crew_undo;
pub mod knowledge_reach;
pub mod proven_alone;
pub mod review_targets;
pub mod routes;
pub mod run_profile;
pub mod schedules;
pub mod scope_targets;
mod slots;
pub mod study_claims;
pub mod taint;
pub mod unwatched;
pub mod waits_elsewhere;
