//! Crashes, kept and answered (`core/crash` in the Kotlin tree, Phase K, `K.md` §3½): an entry of the journal and its
//! fingerprint, the journal's names and cap, the last run read off the diagnostic log, and a fingerprint's standing in
//! the release notes kept.
//!
//! Parity lanes: `crash-journal` and `crash-status`. [`crash_pattern`] is Rust's own.

pub mod crash_entry;
pub mod crash_pattern;
pub mod crash_status;

pub use crash_entry::CrashEntry;
