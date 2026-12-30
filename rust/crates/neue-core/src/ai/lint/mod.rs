//! A rule for every mistake Ai makes (IMPROVEMENTS 132, `docs/AI-REDTEAM.md`'s blueprint, part 8): one it made becomes a rule as
//! data, in one of a few fixed forms, so that code refuses the same again and no model has to remember it.
//!
//! - [`rule`]: what a rule is, and how a deck's rules are kept (`ai/rules/<deck>.json`) and brought together by a sync.
//! - [`claim`]: what is held to them: an entry of the playbook, a siding plan or a passage, as one shape for every door.
//! - [`forms`]: the five forms: how one is filled in, what it refuses, and what it says as a sentence.
//! - [`notice`]: the mistakes the app notices by itself, and the tool by which Ai drafts a rule of one it is told of.
//! - [`standing`]: whether a rule counts now. It is worked out from what is kept each time and never written, so a rule from another
//!   device, or one whose card or deck changed, is tested where it is used.
//!
//! **A rule only ever refuses.** Nothing here lets anything through that another check would stop. The rules of the game that Ai
//! is told are [`super::rules`], and have nothing to do with these.
//!
//! Held by `tests/lint.rs`: no Kotlin came before it.

pub mod claim;
pub mod forms;
pub mod notice;
pub mod rule;
pub mod standing;
