//! `core/operator`: Claude at the desk, working for kai from outside the app. What decides behind its server: who may knock
//! ([`operator_door`]), the tools ([`operator_tools`]) and what none may do ([`operator_reach`], [`operator_files`]), the lock
//! that keeps Ai's word from being a permission ([`operator_lock`]) and the messages it holds on ([`operator_inbox`],
//! [`claude_channel`]), Claude's Keep ([`operator_keep`]), the records and what is read off them ([`operator_log`],
//! [`operator_requests`], [`decision_log`], [`operator_digest`], [`run_hours`], [`paired_measures`], [`runs_brief`]), the window
//! as it is seen ([`desk_sight`]), the tunnel ([`operator_probe`], [`tunnel_health`]) and updates with nobody there
//! ([`unattended`]).
//!
//! The server, the desk's window and the processes are R6.8's. Clocks and files are handed in.

pub mod campaign_seat;
pub mod claude_channel;
pub mod connection_model;
pub mod decision_log;
pub mod desk_sight;
pub mod goal_seat;
pub mod held_questions;
pub mod operator_codes;
pub mod operator_digest;
pub mod operator_door;
pub mod operator_files;
pub mod operator_inbox;
pub mod operator_keep;
pub mod operator_lock;
pub mod operator_log;
pub mod operator_prefs_view;
pub mod operator_probe;
pub mod operator_reach;
pub mod operator_requests;
pub mod operator_tools;
pub mod paired_measures;
pub mod run_hours;
pub mod runs_brief;
pub mod tunnel_health;
pub mod unattended;
