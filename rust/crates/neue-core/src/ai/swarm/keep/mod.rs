//! `core/ai/swarm/keep`: what a unit writes becoming knowledge. A draft ([`draft`]) is held apart from the stores; the code
//! gates judge it first ([`keep_gates`], with [`injection_signs`] and [`seminar_cite`]), and a refusal is final. Then an
//! advisor other than its writer ([`keeper_pick`]) is handed a brief built by code ([`keeper_brief`], [`unit_job`], [`conflicts`]) and
//! answers by one tool ([`keeper_verdict`]), whose unread answer is a Hold. A kept draft is applied by [`keep_apply`], every
//! decision is a line of the journal ([`keep_journal`]), and how far the person agrees is [`keeper_calibration`].

pub mod chapter;
pub mod conflicts;
pub mod draft;
pub mod held_over;
pub mod injection_signs;
pub mod keep_apply;
pub mod keep_gates;
pub mod keep_journal;
pub mod keeper_brief;
pub mod keeper_calibration;
pub mod keeper_pick;
pub mod keeper_verdict;
pub mod seminar_cite;
pub mod unit_job;
