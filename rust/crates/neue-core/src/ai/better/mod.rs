//! What the app keeps of how Ai works, so that a change to it can be looked at and undone (improvement 133). Rust's own: the
//! Kotlin app has none of it. Nothing here asks a model, and nothing here changes anything by itself.

pub mod skill_versions;
pub mod weak;
