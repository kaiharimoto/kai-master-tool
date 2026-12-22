//! Sync between a person's devices (`core/sync` in the Kotlin tree). So far: what names a file's content ([`sha256`]), and
//! how two devices' copies of what Ai learned, and of a guide's suggestions, become one ([`sync_merges`]).

pub mod sha256;
pub mod sync_merges;
